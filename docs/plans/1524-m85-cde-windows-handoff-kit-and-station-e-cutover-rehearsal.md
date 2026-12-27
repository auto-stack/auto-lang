---
id: 1524
title: M8.5-CDE：Windows x64 / VMware Aunix x64 一键交接套件（C/D）与 Station E 隔离沙箱切换退役全流程预演
status: ready
base: master
milestone: v0.6-M8.5
owner: aace-platform-lead
created: 2026-12-28
depends_on: [1519, 1523]
worktree: /home/zpm/autostack/.wt/lang-1524
branch: plan-1524-dev
artifacts_dir: /home/zpm/autostack/plan-artifacts/plan-1524
---

# PLAN-1524 · M8.5-CDE：Windows x64 / VMware Aunix x64 一键交接套件（C/D）与 Station E 隔离沙箱切换退役全流程预演

[M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-cd) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [Design 78 §5](../design/78-v06-aace-and-product-architecture.md#cutover) · [Station A 签收清单](../guides/m85-station-a-signoff-and-handoff.md) · [Station B 实测清单](../guides/m85-station-b-kvm-verification.md)

## 0. 任务定位与平台诚实红线

严格遵守 `v06-m4-m13-platforms.md#m85` 与 `Design 78 §5`：
- **绝不在 Spark Linux ARM64 上编造或代签 Station C（Windows x64）或 Station D（VMware Aunix x64）！**
- **在未取得 Windows C/D 同版通过收据（或用户显式书面豁免）前，绝不在 `master` 上切换生产默认 `RACE → AACE` 或物理删除主仓 RACE / 5 份盘上手写语法源码！**

本案在严格守住上述红线的前提下，将 Spark 侧可交付的最终两块拼图一次做到 100% 工程就绪：
1. **Windows x64（Station C）& VMware Aunix x64（Station D）自包含交接验证套件（`m85.windows-cd-handoff/1`）**：
   - 冻结 10 仓可从 Git 实际领取的统一提交、依赖锁、M8 三路恢复种子与 Station A/B 全部收据 SHA-256；
   - 提供跨平台（Python 3 标准库，Windows/Linux 均可直接运行）的验证清单与收据校验器 `scripts/m85_cd_windows_handoff.py`，完整覆盖：
     * **Station C（Windows x64 · `auto-lang` + `auto-ui`）**：保持 RACE 默认 + 显式 `--ace-impl=auto` 双轨对照、MSVC / PE / COFF / DLL / Win64 ABI、原生三代固定点与恢复、SDK / 插件 / IDE / 真实桌面 / 安装升级与回退、021 移交的 `session_restore.rs:476` 清理句柄占用（OS error 32）、以及 `v06-m4-m13-platforms.md` 中 M4–M8 全部 Windows 列项；通过后输出 Linux AMD64 目标制备清单与应用组合。
     * **Station D（VMware Aunix x64 · `auto-os`）**：Windows 运行 VMware 启动 Aunix x64、同源 AMD64 ELF/动态加载器/SysV ABI/实际库、已登录 Wayland 真交互（补 021 未验项）、系统服务、6 款首发应用、升级保数据、失效与回退，以及 M4–M8 全部 Aunix x64 列项；
   - 内置**严格跨端反代签门禁**：拒绝任何在 `aarch64` / 非 Windows 宿主上生成的 Station C 收据（`M85_CD_WRONG_HOST_ARCH`）或非 `x86_64` 来宾的 Station D 收据，确保 C/D 收据必须由真实 Windows/VMware 产出！
2. **Station E 隔离沙箱切换、回退与物理退役全流程真实预演（`m85.station-e-rehearsal/1`）**：
   - 在临时隔离丢弃 worktree（`$P/e-rehearsal-wt`，运行结束即彻底销毁，**`master` 零改动！**）中**真实执行完整 Station E 动作**：
     1. 冻结兼容 RACE 恢复清单（标签 `v0.6-M8` / `v0.6-M7`、三路恢复收据 `83d2b79ed62e…`、10 仓锁）；
     2. 在沙箱中将 `crates/auto-host-runtime/src/ace_impl.rs` 的默认实现从 `AceImplChoice::Rust` 切换为 `AceImplChoice::Auto` 并同步 `is_default()` / `default_auto()` / 测试断言，编译验证**省略 `--ace-impl` 即默认运行 AACE**（`origin == default_omitted`, `ace_impl == "auto"`, `race_invocations == 0`, `project_rs_invocations == 0`）；
     3. 验证**显式回退路径**（`--ace-impl=rust` 仍可受控切回 RACE），并核对 `auto-man` `CS-34..37` 切换补丁清单；
     4. 在沙箱中**真实物理删除**盘上 5 份旧手写语法源码（`aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at`，实证 `Parser-022` T-06 删码可行性！）并移除 `crates/auto-lang-ace-host/src/project.rs` 与 `crates/ace-frontend-autoparser` 在 AACE 路径上的任何可见残留；
     5. 在已物理删码的沙箱中**重新构建与实跑**：`auto-host-runtime` 单元全绿、重编 `m8-aace-cli` 验证省略 `--ace-impl` 默认走 AACE 跑通 `check`/`run`/`build`/`emit-rust`/`gen-frontend` 与 6 款代表应用验证、验证**故意移除 SDK/篡改 1B 时 fail-closed（零静默回落）**、核验三路恢复冻结材料完好；
     6. 彻底销毁沙箱 worktree（`leftover_worktrees == 0`），并复核 `master` 依然保持 **RACE 默认**且盘上 5/5 手写语法源码 **0 字节改动**！

## 1. 写入范围（严格划界）

- `scripts/m85_cd_windows_handoff.py`（新增：Windows Station C & VMware Station D 跨仓交接清单生成器与反代签收据校验器）
- `scripts/m85_e_cutover_rehearsal.py`（新增：Station E 隔离沙箱默认切换 + 回退 + 物理删码重建 + fail-closed 全流程预演驱动与校验器）
- `scripts/test_m85_cde_readiness.py`（新增：C/D 反代签负控 + E 沙箱收据与文档快速单测，耗时 `<= 10.000s`，零隐式构建）
- `docs/guides/m85-windows-cd-handoff-and-e-rehearsal.md`（新增：Windows C/D 一键交接手册与 Station E 沙箱切换预演实证报告）
- `docs/design/strategy/v06-m85-delivery-roadmap.md`（回填 Station C/D 交接包与 Station E 沙箱预演状态）

## 2. 交付与验收项（Tasks & Verification）

- [ ] **T-01（Windows C/D 交接冻结包与反代签校验器）**：生成 `$P/m85-cd/windows-cd-handoff-manifest.json`（Schema `m85.windows-cd-handoff/1`），包含 10 仓确定提交/锁、Station A & B 收据 SHA-256、M4–M8 逐项 Windows/Aunix x64 核查表、精确复建命令与反代签校验（Spark `aarch64` 假冒 C/D 收据必拒）。
- [ ] **T-02（Station E 隔离沙箱切换 + 回退 + 物理删码重建全流程实跑）**：实跑 `python3 -B scripts/m85_e_cutover_rehearsal.py --run --out "$P/m85-e"`，在临时沙箱 worktree 中完成默认切换 `Rust → Auto`、回退验证、物理删除 5 份盘上手写语法源码、重编与实跑默认 AACE CLI/SDK/6 应用与故障 fail-closed，随后销毁沙箱 worktree（`leftover_worktrees == 0`），落盘 `$P/m85-e/station-e-rehearsal-receipt.json`（Schema `m85.station-e-rehearsal/1`）。
- [ ] **T-03（主线守恒与快速门禁全绿）**：`test_m85_cde_readiness.py` 全绿（`<= 10.000s`），全部 M8 & M8.5 快速门禁全绿；`master` 默认实现仍为 `RACE`，`git diff aac/syntax/` 为空（5/5 盘上手写语法源码 SHA-256 守恒），0 符号链接，0 残留 worktree。
- [ ] **T-04（权威交接与预演报告文档）**：编写 `docs/guides/m85-windows-cd-handoff-and-e-rehearsal.md` 并回填 `docs/design/strategy/v06-m85-delivery-roadmap.md`。

## 3. 规范增量（Spec Delta）

- **`SD-1524-01`**：冻结 `m85.windows-cd-handoff/1`（含跨端反代签门禁）与 `m85.station-e-rehearsal/1`（沙箱切换、回退与物理退役全流程预演收据），确保收到 Windows C/D 同版收据（或显式豁免）后即可零风险一键执行正式 Station E 切换。
