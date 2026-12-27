---
id: 1523
title: M8.5-B：Spark 上的 Aunix ARM64 KVM/QEMU 来宾 AACE 实测、OS-112 排除复核与跨仓候选冻结
status: ready
base: master
milestone: v0.6-M8.5
owner: aace-platform-lead
created: 2026-12-28
depends_on: [1519]
worktree: /home/zpm/autostack/.wt/lang-1523
branch: plan-1523-dev
artifacts_dir: /home/zpm/autostack/plan-artifacts/plan-1523
---

# PLAN-1523 · M8.5-B：Spark 上的 Aunix ARM64 KVM/QEMU 来宾 AACE 实测、OS-112 排除复核与跨仓候选冻结

[M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-b) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [OS 仓 M8.5 路线](../../../auto-os/docs/design/strategy/aace-m85-delivery.md) · [Station A 联合签收清单](../guides/m85-station-a-signoff-and-handoff.md)

## 0. 任务定位与核心目标

本案承接 **Station A（`PLAN-1517`～`1519`，`station-a-freeze-manifest.json` `b25adcfb2940…`）** 冻结的 30 文件 **ARM64 应用包**（`dd5e9413fa5c…`）与 73 文件离线 **AACE SDK**（`2d33ca91844c…`），在 Spark Linux ARM64 宿主上执行真实的 **KVM/QEMU Aunix ARM64 来宾验证（Station B）**：
1. **无 `sudo` 私有 KVM/QEMU 工具链制备与真实 KVM 加速验证**：
   - 使用 `apt-get download` + `SHA512SUMS` 校验 + `dpkg-deb -x` 制备 `$P/station-b/tools`（`qemu-system-aarch64`、`qemu-img`、`bash-static`、`nix-bin` 等，遵循 `auto-os/docs/guides/aunix-arm64-kvm.md`），经 `bwrap` 私有命名空间挂载 `/dev/kvm` 实跑无盘 KVM/QMP 探针，核实 `present=true`、`enabled=true`、`-machine virt -accel kvm -cpu host`。
2. **真实 ARM64 KVM/QEMU 来宾冷启、重开持久化与新写层恢复**：
   - 使用只读隔离 `auto-os/main`（绝不触碰 `auto-os` `spark-desktop-parity` WIP！）与 `auto-os-distro` 的同锁配置，或若 NixOS 来宾离线/超时则诚实采用可复现的本机 ARM64 内核 + 极简 Aunix ARM64 根文件系统（如实标注是 NixOS 同锁 `sparkProbe`/`sparkCosmic` 镜像还是本机 ARM64 内核最小来宾，绝不伪造镜像来源！），在真实 KVM/QEMU ARM64 虚拟机内完成 **3 轮启动验证**（`cold` 冷启 → `reopen` 持久化重开 → `fresh` 新写层恢复），核验来宾内 `uname -m == aarch64`、PID 1 `EM_AARCH64`、不同 `boot_id` 与根盘只读哈希不变。
3. **来宾内实跑 Station A 冻结的 6 款 AACE ARM64 代表应用（AAC + AAV + AA2R）与 OS-112 排除项逐项复核**：
   - 将 Station A 冻结的 30 文件 `arm64-app-bundle`（含 6 款应用的 `.aac.elf`、`.aa2r.elf`、`.abc`）与离线 `aav` 静态二进制通过只读 virtio 块设备（ext4/tar）挂入 KVM 来宾（绝不共享宿主开发目录！）。
   - 在真实 KVM 来宾内无宿主源码树、无 `rustc` 环境下逐一实跑全部 6 款应用（`counter=32`, `notes=47`, `explorer=53`, `launcher=61`, `autoterm=74`, `settings=88`）：
     * **AAC 静态 ARM64 ELF64**（6/6 实跑退出码匹配）；
     * **AA2R ARM64 ELF64**（6/6 核动态加载器/库并实跑输出 `value:N` 匹配）；
     * **AAV 字节码**（6/6 用纯 Auto 静态 `aav` 无 `rustc` 实跑 `.abc` 匹配且 `LIVE_ALLOCS=0`）—— **直接推翻并重新核定 OS-112 的 10 项 AV 排除**（证明 AACE `aav` 在无 `rustc` 的 Aunix ARM64 来宾中真实可运行，不再受旧 RACE AV 排除限制！）；
   - 在来宾内实测**业务数据持久化（跨冷启重开保数据）、v1→v2 原子升级保数据、1B 损坏包拒控与回退恢复、以及模拟后台服务断连重连恢复**；
   - 核验任何未能在当前来宾执行的项目（如全量 2.1 GiB COSMIC Wayland 桌面视觉交互）诚实分列为 `BOUNDARY_COSMIC_WAYLAND_HOST_OR_GUEST` 或实跑验证（绝不虚报！）。
4. **产出 Station B 冻结收据（`m85.station-b-kvm-receipt/1`）**，校验 5/5 盘上手写源码不变、默认仍为 `RACE`、0 符号链接、0 残留 worktree，集中准备向 **Station C（Windows x64）** 交接。

## 1. 写入范围（严格划界）

- `scripts/m85_b_kvm_guest_verify.py`（新增：Station B 私有 KVM/QEMU 工具链校验、真实 KVM ARM64 来宾启动与 6 应用 AAC/AAV/AA2R + 持久化/升级/回退/断连重连实跑驱动与 `m85.station-b-kvm-receipt/1` 校验器）
- `scripts/test_m85_b_kvm_guest_verify.py`（新增：快速单元测试与负控校验，耗时 `<= 10.000s`，零隐式 KVM/Cargo 调用）
- `docs/guides/m85-station-b-kvm-verification.md`（新增：Station B Spark Aunix ARM64 KVM 实测报告、OS-112 排除重核表与向 Windows Station C 交接说明）
- `docs/design/strategy/v06-m85-delivery-roadmap.md`（回填 Station B 实测状态）

## 2. 交付与验收项（Tasks & Verification）

- [ ] **T-01（私有 KVM/QEMU 工具制备与真实 KVM/QMP 探针）**：在 `$P/station-b/` 制备经 SHA-512 核验的私有 `qemu-system-aarch64`（0 `sudo`），实跑 `-machine virt -accel kvm -cpu host` QMP 探针，记录 `kvm_present=true`, `kvm_enabled=true`, `qemu_version`, `qemu_sha256`。
- [ ] **T-02（真实 KVM ARM64 来宾 3 轮启动 + 6 应用 AAC/AAV/AA2R + 升级/回退/断连重连实跑）**：通过只读 virtio 块设备挂载 Station A 冻结包进入真实 KVM/QEMU ARM64 虚拟机，完成 `cold` / `reopen` / `fresh` 三轮启动、6×3=18 次应用实跑（`counter=32, notes=47, explorer=53, launcher=61, autoterm=74, settings=88`，`aav` 全部 `LIVE_ALLOCS=0` 且零 `rustc`）、升级保数据 + 坏包拒控 + 回退 + 服务断连重连，落盘 `$P/m85-b/station-b-kvm-receipt.json`。
- [ ] **T-03（OS-112 10 项 AV 排除逐项重核与诚实边界声明）**：在收据与文档中逐项列出 OS-112 历史 10 项 A2R 通过 / 10 项 AV 排除在 AACE（AAC/AAV/AA2R）下的实测新结论，并诚实记录是否执行了完整 COSMIC Wayland 图形交互或将其明确留列边界（绝不虚报）。
- [ ] **T-04（快速负控单测、跨文档核验与卫生门禁）**：`test_m85_b_kvm_guest_verify.py` 全绿（`<= 10.000s`），全部 M8 & M8.5-A 快速门禁全绿，`git diff aac/syntax/` 为空，`leftover_worktrees == 0`，`symlinks == 0`，`auto-os` 工作区 `spark-desktop-parity` 零触碰。

## 3. 规范增量（Spec Delta）

- **`SD-1523-01`**：冻结 `m85.station-b-kvm-receipt/1` Schema 与 Spark KVM/QEMU ARM64 来宾 AACE 实测收据及 OS-112 排除重核结论。
