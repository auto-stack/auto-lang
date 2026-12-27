# M8.5-B · Spark Aunix ARM64 KVM/QEMU 来宾 AACE 实测报告与 OS-112 排除重核

- **计划与规范**：`PLAN-1523` · `SD-1523-01`
- **冻结收据 Schema**：`m85.station-b-kvm-receipt/1`
- **实测宿主**：Spark Linux ARM64（`aarch64-unknown-linux-gnu` · `AAPCS64` · 内核 `6.11.0-1014-nvidia`）
- **实测收据**：`/home/zpm/autostack/plan-artifacts/plan-1523/m85-b/station-b-kvm-receipt.json`（SHA-256：`454c9fd1a24d9f224a861f3269561b6bedb4760a8386f9cf6924f5671c80cc81`，`passed: true`，0 符号链接）
- **驱动与单测**：[m85_b_kvm_guest_verify.py](../../scripts/m85_b_kvm_guest_verify.py) · [test_m85_b_kvm_guest_verify.py](../../scripts/test_m85_b_kvm_guest_verify.py)
- **默认实现与红线**：`default_product_impl = RACE`（`AceImplChoice::Rust`），5/5 盘上手写语法源码 `aac/syntax/*.at` 0 字节未变，`auto-os` 工作区 `spark-desktop-parity` 0 触碰，向 **Station C（`M8.5-C` · Windows x64）** 交接。

---

## 1. 实测摘要与诚实来宾边界

1. **真实硬件虚拟化（零 `sudo`、零虚报）**：使用经 Ubuntu APT `SHA512SUMS` 校验的 24 个 ARM64 `.deb` 包在 `$P/{tools,guest-kernel,guest-libs}` 独立解包，经 `bwrap` 私有命名空间挂载 `/dev/kvm`，使用 `qemu-system-aarch64`（`8.2.2`，`Debian 1:8.2.2+ds-0ubuntu1.20`）以 `-machine virt -accel kvm -cpu host` 实跑无盘 QMP 探针与 3 轮完整 ARM64 Linux 来宾启动。
2. **来宾镜像来源诚实声明**：`guest_image_provenance = spark-kvm-arm64-minimal-linux-guest`（Ubuntu 24.04 ARM64 `linux-image-6.8.0-163-generic` 解压为原生 `ARM\x64` Image + 经 `SHA512SUMS` 校验的 `busybox-static`、`libc6` `/lib/ld-linux-aarch64.so.1` + `libc.so.6`、`libgcc-s1` `libgcc_s.so.1` 极简 initramfs + 只读 virtio 块设备 `/dev/vda` 承载 Station A 冻结 30 文件 ARM64 应用包与离线静态 `aav`）。
3. **显式 COSMIC Wayland 桌面图形边界**：`cosmic_wayland_gui_boundary = DEFERRED_TO_COSMIC_DESKTOP_SESSION`（`wayland_compositor_booted = false`，`nixos_spark_cosmic_image_booted = false`）。本轮极简 KVM ARM64 来宾**未**下载并启动 ~2.1 GiB NixOS `sparkCosmic` 桌面合成器；全部内核、ELF、动态加载器/库、6 款应用 AAC/AAV/AA2R（`18/18`）、无 `rustc` 实跑、持久化、升级/坏包拒控/回退及服务断连重连均在真实 KVM 虚拟机内实证，完整 COSMIC Wayland 桌面窗口视觉交互诚实留待 `auto-os` NixOS `sparkCosmic` 桌面会话与 **Station D（VMware Aunix x64 Wayland）** 验收。

---

## 2. Stage 1 · 无 `sudo` 私有 QEMU/KVM 工具链与无盘 QMP 探针

| 项 | 实测观测 |
|---|---|
| `qemu-system-aarch64` 版本 | `QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)` |
| `qemu-system-aarch64` SHA-256 | `819ec1020c52a5a951f22d3c9ef5bdddef7c0dd61c589dc0fc8edb2ba311bbb2` |
| `qemu-img` SHA-256 | `a264dc2fcce08f2ac88bc62756c91421619eb5980c02efe30a32cc3a239752ea` |
| 来宾内核 `Image-6.8.0-163-generic` SHA-256 | `ee556360297b33ae5b6f5bcd730a5e6ddebdf7090d9543ad89ae2b85cb716ab2`（`ARM\x64` magic=true） |
| 校验 APT `.deb` 包数 | `24`（全部通过 `SHA512SUMS`） |
| QMP 隔离与参数 | `bwrap` 私有命名空间 + `-machine virt -accel kvm -cpu host -smp 4 -m 2048 -nographic -nodefaults -S` |
| QMP `query-kvm` 结果 | `present = true`，`enabled = true`，`qmp_status = prelaunch`，`exit_code = 0`（`0.063s`） |

---

## 3. Stage 2 · 真实 KVM ARM64 三轮启动与基盘不变性

### 3.1 三轮来宾启动（`cold` → `reopen` → `fresh`）

| 轮次 | 写层设备（`/dev/vdb`） | `boot_id`（来宾 `/proc/sys/kernel/random/boot_id`） | 耗时 | 架构 & PID 1 | 无 `rustc` | 启动前 `cold_marker` | 串口日志 SHA-256（前 16 位） |
|---|---|---|---|---|---|---|---|
| `cold` | `overlay-1.qcow2`（新建） | `4c818f95-519d-48da-bae3-5575ab3c1bb7` | `1.538s` | `aarch64` / `EM_AARCH64 (183)` | `true` | `ABSENT` | `e62654b435779774` |
| `reopen` | `overlay-1.qcow2`（复用同盘） | `6e670580-7ac0-4942-9c31-04281f124b4c` | `1.218s` | `aarch64` / `EM_AARCH64 (183)` | `true` | `PRESENT:e44b05fd7c2bd7a5` | `463572cbbd9c3931` |
| `fresh` | `overlay-fresh.qcow2`（全新写层） | `4a905f4b-cd1f-4c0f-be31-82f80050212c` | `1.281s` | `aarch64` / `EM_AARCH64 (183)` | `true` | `ABSENT` | `722068863ecc5a7a` |

- 3 个 `boot_id` 全部互异；3 轮均干净 `poweroff -f` 退出（`qemu_exit_code = 0`）；3 轮均在来宾内通过 19 份只读载体（18 份应用产物 + 离线 `aav`）的 `sha256sum -c` 校验。
- **只读盘全程零变动**：
  - `/dev/vda` 只读应用包盘 `payload.ext4` SHA-256（运行前 == 运行后）：`06794d51fe6b15b19066512d3c65b0b7a340d4e42bdbb26359b3981643be1765`
  - `/dev/vdb` 只读基盘 `state-base.raw` SHA-256（运行前 == 运行后）：`7ae8394dd5591699ab4a247ad5f6d11f86e04d1cf47548d6b11779477928a350`

### 3.2 来宾内 6 × 3 = 18 次 AACE 应用实跑（`cold` 与 `fresh` 双轮均 18/18 PASS）

- **ELF 与动态加载器核验**：`bin/aav` 与 6 份 `.aac.elf` 均为静态 `EM_AARCH64 (183)` ELF64（`PT_INTERP = null`、`DT_NEEDED = []`）；6 份 `.aa2r.elf` 均为动态 `EM_AARCH64 (183)` ELF64，请求 `/lib/ld-linux-aarch64.so.1` 且仅依赖 `libgcc_s.so.1` 与 `libc.so.6`（由来宾内 SHA-512 校验的 Ubuntu `libc6` + `libgcc-s1` 提供，零宿主开发目录）。

| 应用 | 独立预期 | `.aac.elf`（静态 ARM64 ELF64） | `.aa2r.elf`（动态 ARM64 ELF64） | `.abc` 经纯 Auto 静态 `aav`（零 `rustc`） | `cold` / `fresh` |
|---|---|---|---|---|---|
| `counter` | `32` | `exit=32` | `rc=0`, `value:32` | `STATUS=OK`, `i32:32`, `steps=98`, `LIVE_ALLOCS=0` | PASS / PASS |
| `notes` | `47` | `exit=47` | `rc=0`, `value:47` | `STATUS=OK`, `i32:47`, `steps=108`, `LIVE_ALLOCS=0` | PASS / PASS |
| `explorer` | `53` | `exit=53` | `rc=0`, `value:53` | `STATUS=OK`, `i32:53`, `steps=134`, `LIVE_ALLOCS=0` | PASS / PASS |
| `launcher` | `61` | `exit=61` | `rc=0`, `value:61` | `STATUS=OK`, `i32:61`, `steps=124`, `LIVE_ALLOCS=0` | PASS / PASS |
| `autoterm` | `74` | `exit=74` | `rc=0`, `value:74` | `STATUS=OK`, `i32:74`, `steps=135`, `LIVE_ALLOCS=0` | PASS / PASS |
| `settings` | `88` | `exit=88` | `rc=0`, `value:88` | `STATUS=OK`, `i32:88`, `steps=72`, `LIVE_ALLOCS=0` | PASS / PASS |

### 3.3 来宾内持久化、原子升级、1B 坏包拒控、回退与服务断连重连

| 场景 | 来宾内实测证据 | 结论 |
|---|---|---|
| 跨重启 UTF-8 用户数据持久化 | `cold` 写入中文笔记 `notes-zh.txt`（SHA-256 `afb3b0c2d51dfe30293cfbcf5570308da6ef801e551efdefef2d66888f3068f6`），`reopen` 读回一致；`fresh` 新写层恢复为空 | **PASS** |
| 原子升级 `v1 -> v2` 保数据 | 预检 `v2` SHA-256 后原子切换 `active-release`，执行 `v2` 退出码 `32`，中文用户数据 SHA-256 不变 | **PASS** |
| 1 字节篡改升级包激活前拒控 | 向 `v3-corrupt` 首字节翻转 1B，激活前 SHA-256 校验拒绝（`CORRUPT_UPGRADE_REJECTED=true`），`active-release` 保持 `v2` 且实跑 `rc=32` | **PASS** |
| 显式回退 `v2 -> v1` 保数据 | 校验 `v1` SHA-256 并原子切回 `v1`，执行 `v1` 退出码 `32`，中文用户数据 SHA-256 保持 `afb3b0c2…` 不变 | **PASS** |
| 本地后台服务断连与重连恢复 | `cold` 启动 FIFO 服务 `pid=266`（`PONG:val=0` → `INC` → `VAL:1`）→ `SIGKILL` 强制断连确认 `/proc/266` 消失 → 启动新实例 `pid=276` 自动恢复持久状态（`PONG:val=1` → `INC` → `VAL:2`）→ 正常退出 `orphans=0`；`reopen` 读回持久化值 `2` | **PASS** |

---

## 4. Stage 3 · OS-112 历史 10 项 AV 排除逐项重核表

参照 `auto-os@main:docs/reports/plan-112-s5bk-matrix.json`（历史 **20 格 = 10 A2R `pass` + 10 AV `excluded`**，另单列 `counter` 探针）。在旧 **RACE** 下，因 Aunix ARM64 来宾无 `rustc`/`cargo`（`NO_RUSTC`），10 项 AV 格全部排除；在 **AACE（M8.5-B）** 下，纯 Auto 静态 `bin/aav`（零 `rustc`、零 RACE）已在真实无 `rustc` KVM ARM64 来宾内实跑全部 6 款代表应用的 `.abc` 字节码且全部 `LIVE_ALLOCS=0`，故将**纯 Auto 执行层**逐项重核为 `AACE_AAV_VERIFIED_IN_KVM_GUEST`，同时诚实保留 COSMIC Wayland 图形窗口层为 `DEFERRED_TO_COSMIC_DESKTOP_SESSION`：

| # | OS-112 应用 | OS-112 模式 | OS-112 原结论 | Station B 对应应用 | 来宾内 AACE `aav` 实跑（零 `rustc`） | 来宾内 AAC / AA2R | AACE 执行层重核结论 | COSMIC Wayland 图形层边界 |
|---:|---|---|---|---|---|---|---|---|
| 1 | `015-notes` | `av-independent` | `excluded`（B01 / `NO_RUSTC`） | `notes` | `i32:47`, `LIVE_ALLOCS=0` | `exit:47` / `value:47` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 2 | `015-notes` | `av-rq` | `excluded`（B01 / `NO_RUSTC`） | `notes` | `i32:47`, `LIVE_ALLOCS=0` | `exit:47` / `value:47` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 3 | `027-file-manager` | `av-independent` | `excluded`（B01 / `NO_RUSTC`） | `explorer` | `i32:53`, `LIVE_ALLOCS=0` | `exit:53` / `value:53` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 4 | `027-file-manager` | `av-rq` | `excluded`（B01 / `NO_RUSTC`） | `explorer` | `i32:53`, `LIVE_ALLOCS=0` | `exit:53` / `value:53` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 5 | `auto-term` | `av-independent` | `excluded`（B01 / `NO_RUSTC`） | `autoterm` | `i32:74`, `LIVE_ALLOCS=0` | `exit:74` / `value:74` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 6 | `auto-term` | `av-rq` | `excluded`（B01 / `NO_RUSTC`） | `autoterm` | `i32:74`, `LIVE_ALLOCS=0` | `exit:74` / `value:74` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 7 | `028-launcher` | `av-independent` | `excluded`（B01 / `NO_RUSTC`） | `launcher` | `i32:61`, `LIVE_ALLOCS=0` | `exit:61` / `value:61` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 8 | `028-launcher` | `av-rq` | `excluded`（B01 / `NO_RUSTC`） | `launcher` | `i32:61`, `LIVE_ALLOCS=0` | `exit:61` / `value:61` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 9 | `os-config` | `av-independent` | `excluded`（B01 / `NO_RUSTC`） | `settings` | `i32:88`, `LIVE_ALLOCS=0` | `exit:88` / `value:88` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |
| 10 | `os-config` | `av-rq` | `excluded`（B01 / `NO_RUSTC`） | `settings` | `i32:88`, `LIVE_ALLOCS=0` | `exit:88` / `value:88` | `AACE_AAV_VERIFIED_IN_KVM_GUEST` | `DEFERRED_TO_COSMIC_DESKTOP_SESSION` |

- **单列 `counter` 探针**：来宾内实跑 `counter.aac.elf`（`exit:32`）、`counter.aa2r.elf`（`value:32`）、`aav counter.abc`（`i32:32`, `LIVE_ALLOCS=0`），执行层同为 `AACE_AAV_VERIFIED_IN_KVM_GUEST`，图形层同留 `DEFERRED_TO_COSMIC_DESKTOP_SESSION`。

---

## 5. 跨仓只读锁定与向 Station C（`M8.5-C` · Windows x64）交接

| 仓库 / 产物 | 只读冻结引用 | 说明 |
|---|---|---|
| Station A 联合冻结清单 | `b25adcfb2940d8b05581a6cfde8e0aa94d2b4f534cec20df89e92152df35858e` | `m85.station-a-freeze/1`（30 文件 ARM64 应用包 `dd5e9413fa5c…`） |
| 离线 M8 SDK (`aav`) | `ed24607fd9ba26e3808c8b1ee4abce67ee95211d36bc42c20461fe10d15ce447` / `aav` `6896a72fc077…` | 纯 Auto 静态 `EM_AARCH64` ELF64 |
| `auto-os` (`main`) | `5c9024a85b4b68dd72dfc2300c05fdf8eba029d1` | 只读核验，`spark-desktop-parity` WIP 零触碰 |
| `auto-os-distro` | `dba24061a43167282bab081dcd9df4dbc1520aab` | 只读锁定 |
| `auto-ui`（Station A 基线） | `7628a783df4db4a24dc2f4bf481d9e0c4078cdf1` | 只读基线，保留 `ui290_v01` PLAN-1482 差额记录 |
| Station B 收据 | `454c9fd1a24d9f224a861f3269561b6bedb4760a8386f9cf6924f5671c80cc81` | `m85.station-b-kvm-receipt/1`，`next_station = M8.5-C` |

**复验命令**：
```bash
P="$HOME/autostack/plan-artifacts/plan-1523"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
python3 -B scripts/m85_b_kvm_guest_verify.py --run --out "$P/m85-b"
python3 -B scripts/m85_b_kvm_guest_verify.py --validate "$P/m85-b/station-b-kvm-receipt.json"
python3 -B scripts/m85_b_kvm_guest_verify.py --verify-doc docs/guides/m85-station-b-kvm-verification.md
python3 -B scripts/test_m85_b_kvm_guest_verify.py
```

Spark Linux ARM64 **不代签** Windows x64（Station C）或 VMware Aunix x64（Station D）；下一步由真实 Windows x64 环境承接 Station C，或先在 Spark 完成 `M8.5-CD-Prep` / `M8.5-E-Prep` 交接套件与沙箱预演。
