# M8.5 Windows 端接收与续行手册（Station C Windows x64 → Station D VMware Aunix x64 → Station E 交回）

2026-12-28 · [M8.5 总路线图](../design/strategy/v06-m85-delivery-roadmap.md) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [Station A 签收清单](m85-station-a-signoff-and-handoff.md) · [Station B KVM 实测报告](m85-station-b-kvm-verification.md) · [C/D 交接清单与 E 沙箱预演报告](m85-windows-cd-handoff-and-e-rehearsal.md) · [OS 仓 M8.5 交付路线](../../../auto-os/docs/design/strategy/aace-m85-delivery.md)

> **本手册用途**：供您在 **Windows x64** 开发机上直接拉取 Spark 端已推送的 M8.5 冻结候选，按顺序完成 **Station C（Windows x64）** 与 **Station D（Windows 上 VMware Aunix x64）**，并产出可通过反代签门禁（[m85_cd_windows_handoff.py](../../scripts/m85_cd_windows_handoff.py)）验证的两份收据，回交后执行 **Station E 四站双轨联合签收（`v0.6-M8.5`）**。**按 2026-12-29 用户裁定，M8.5-E 保留 RACE 默认与双轨并行，不删 RACE 及 5 份盘上手写语法源码**；`PLAN-1524` 预演的默认切换与物理退役规程后置至 M9+（库级、`AA2R` 与真实应用齐平后）或 v0.6 最终收官阶段里程碑。

---

## 1. Spark 端已完成与已冻结边界（无需在 Windows 重复）

Spark Linux ARM64 侧已完成并归档全部 5 案（全部首轮独立复审 `pass`，86/86 快速门禁全绿）：
- **M8.5-A（`PLAN-1517` / `1518` / `1519`）**：双轨显式选择器与 8 步往返切轨零串扰、14 项同源同预算三后端双轨矩阵（`0 UNRESOLVED_DIFF / 0 FAIL / 0 false_accepts`）、CLI/SDK/安装升级/IDE/LSP/UI-AGE 与 6 款首发代表应用（`counter=32, notes=47, explorer=53, launcher=61, autoterm=74, settings=88`）双轨 6/6 `EXACT_MATCH`、冻结 30 文件 ARM64 应用包。
- **M8.5-B（`PLAN-1523`）**：免 `sudo` 私有 `qemu-system-aarch64 8.2.2` + 真实 `/dev/kvm` QMP 探针 + 3 轮 KVM ARM64 来宾启动（`cold` / `reopen` / `fresh`），无 `rustc` 来宾内 6×3=18 项 AACE 应用（`AAC`/`AA2R`/`AAV` 全 `LIVE_ALLOCS=0`）与持久化/原子升级/1B 坏包拒控/回退/FIFO 服务断连重连全通，OS-112 10 项 AV 排除在执行层全部重核通过（完整 COSMIC Wayland 桌面视觉交互边界诚实留列并由 Station D 补齐）。
- **M8.5-CDE（`PLAN-1524`）**：防代签 C/D 交接门禁 + **Station E 独立临时沙箱全流程实证**（默认切 `Auto` + 显式 `--ace-impl=rust` 回退 + 物理删除 5 份盘上手写语法源码后重编实跑 5 命令与 6 应用全通 + 缺件/1B 篡改 fail-closed），同时保证主线 `master` 保持 **RACE 默认**且 5/5 手写源码零改动。

---

## 2. 第一步：Windows 端 Git 同步与版本核对（PowerShell）

请在 Windows 工作区拉取以下确定提交（**切勿混入 `auto-ui`/`auto-os` 的未合入 WIP 分支**）：

```powershell
# 在你的 autostack 根目录执行（按需替换盘符/目录）
$ErrorActionPreference = "Stop"

# 1. 核心仓拉取最新主线与标签
git -C auto-lang fetch --tags origin
git -C auto-lang checkout master
git -C auto-lang pull --ff-only origin master

git -C auto-parser fetch --tags origin
git -C auto-parser checkout main
git -C auto-parser pull --ff-only origin main

# 2. 对齐外仓主分支（仅读/按基准验证）
git -C auto-ui fetch origin
git -C auto-man fetch origin
git -C auto-os fetch origin

# 3. 核对关键提交与标签
git -C auto-lang rev-parse --short HEAD          # 应包含 PLAN-1517/1518/1519/1523/1524 及本手册
git -C auto-lang rev-parse --short v0.6-M8       # ce14f1e7b9
git -C auto-parser rev-parse --short HEAD        # d167ed8 (v0.6-M8)
git -C auto-man rev-parse --short origin/master  # 599270e
git -C auto-ui rev-parse --short origin/master   # 05c8068 (M6/M8 只读基线 7628a783)
git -C auto-os rev-parse --short origin/main     # 5c9024a
```

### 2.1 在 Windows 端跑通基线自检与生成本地交接清单

```powershell
cd auto-lang
$P = Join-Path (Resolve-Path "..") "plan-artifacts\m85-win-cd"
New-Item -ItemType Directory -Force -Path "$P\tmp", "$P\m85-cd", "$P\station-c", "$P\station-d" | Out-Null
$env:AUTO_PLAN_ARTIFACTS = $P
$env:TMPDIR = "$P\tmp"
$env:CARGO_BUILD_JOBS = "4"
$env:RUSTC_WRAPPER = ""

# 确认主线仍为 RACE 默认、5 份手写源码零改动、C/D 校验脚本在 Windows Python 3 下正常通过
python -B scripts/test_m85_cde_readiness.py
python -B scripts/test_m85_dual_track_gate.py
python -B scripts/aace-module-dependencies.py --check --check-m8-isolation
git diff aac/syntax/
```

---

## 3. 第二步：执行 Station C（Windows x64 · `auto-lang` + `auto-ui`）

> **红线**：Station C 全程保留 **RACE 为默认实现**，用显式 `--ace-impl=auto` / `AUTO_ACE_IMPL=auto` 双轨对照；绝不靠静默回落、删例或降预算消除差异。

### 3.1 Station C 必验 12 项（`C-01`～`C-12`）实跑指引

| 编号 | 核验目标 | 推荐执行入口（Windows PowerShell） | 通过判据 |
|---|---|---|---|
| `C-01` | 保持 RACE 默认 + 显式 `--ace-impl=auto` 双轨选择与跨轨缓存隔离 | `cargo test -p auto-host-runtime --lib ace_impl` & `cargo test -p auto-host-runtime --lib aace_cli`；构建 `m8-aace-cli` 并核省略 `--ace-impl` 走 RACE（`sdk_probed=false`），显式 `--ace-impl=auto` 缓存键与 RACE 物理不重叠 | 全部通过，0 串轨缓存、0 静默回落 |
| `C-02` | MSVC / PE / COFF / DLL / Win64 ABI 与错目标拒控 | 在 `x86_64-pc-windows-msvc` 下编译运行 Direct AC / AAC 与 A2R / AA2R 产物，核 PE 头 `IMAGE_FILE_MACHINE_AMD64 (0x8664)` 与 Win64 调用约定；向 Windows 消费入口输入同架构 Linux `x86_64` ELF 验证受控拒绝 | 实测通过，异平台 ELF 受控拒绝 |
| `C-03` | Windows 原生三代固定点（`Gen1 → Gen2 == Gen3` PE）与三路独立恢复 | 复用 `PLAN-1508` / `PLAN-1515` 三路流程在 Windows 独立跑通：① 上一版 ACE、② AA2R 零 Auto 种子离线 Rust 快照（`cargo build --offline --locked --release`）、③ 冻结 `v0.6-M7` RACE 逐代推进 | `Gen2 == Gen3` PE 固定点一致，三路收敛至同一候选摘要 |
| `C-04` | M4 Windows 必验项：`checked_events` 12/12 + `lsp_cli_roundtrip_971` + CRLF 换行/路径定位 | 预制 Windows Gen1 编译入口后运行：`cargo test -p ace-aac-syntax`、`cargo test -p ace-aac-frontend`、`cargo test -p ace-aac-incremental`、`cargo test -p ace-aac-syntax-conformance --test m4_checked_events`（12/12）、`lsp_cli_roundtrip_971` 及 Windows 路径与 `\r\n` 定位样本 | 12/12 与全套 PASS，无路径分隔符/CRLF 跨度漂移 |
| `C-05` | M5 Windows SDK、方言插件更新回退与未声明依赖/错宿主工具拒控 | 打包仓外可重定位 Windows x64 离线 AACE SDK（0 符号链接），在干净消费目录验证 `v1 → v2` 升级、坏包/缺件/错目标拒控与回退 | 全部 fail-closed，0 绝对开发路径泄露 |
| `C-06` | M6 Win64 FFI 传参、返回值、DLL 动态装载、回调与异步取消/释放 | 运行 Win64 ABI 布局/回调/`CancelScope`/异步清理测试与 `p1007_foreign_views` 对应 Windows 套件 | Win64 传参与返回分类准确，关闭后释放恰好一次（`live=0`） |
| `C-07` | M7 Windows 种子、前端重生成、PE 固定点与 1143 未闭项逐例去向 | 用纯 Auto `auto-parser-auto.exe` 重生成 5 模块（5/5 & 40/40 逐字节一致），核 1143 未闭项在 Windows 上的逐例状态 | 5/5 & 40/40 逐字节一致，1143 去向诚实登记 |
| `C-08` | M8 Windows 双轨产品安装、跨版升级保 UTF-8 用户数据、坏包拒控与回退 | 在仓外无源码树目录冷装 `v1` → 写 UTF-8 数据 → 升级 `v2` → 注入 1B 坏包拒控 → 回退 `v1` | 用户数据 SHA-256 逐字节保真，坏包激活前拒控 |
| `C-09` | **Parser-021 移交专项**：`session_restore.rs:476` 清理时文件句柄占用（OS error 32） | 在 Windows 实跑 `session_restore` 连续清理/重开压力测试，验证是否复现 `ERROR_SHARING_VIOLATION (os error 32)`；如复现先在源仓修复并重放 | 0 次 OS error 32，清理后无残留句柄与临时目录 |
| `C-10` | 真实 Windows 桌面（`auto-ui` / AGE / RQHost）与 IDE/LSP 双轨实测 | 在 `auto-ui` 实跑 `auto-lsp`、`age-ace-session`、`auto-ui-tools`（对齐 `ui290_v01` PLAN-1482 前移拒控断言）及真实 Windows 桌面应用窗体交互 | 真实窗口首帧/输入/事件/关闭回收全部通过 |
| `C-11` | 同版 Linux AMD64 目标制备清单与 6 款应用组合交接（交 Station D） | 在同一冻结提交下制备 `x86_64-unknown-linux-gnu` 目标产物（6 款首发应用 `counter`/`notes`/`explorer`/`launcher`/`autoterm`/`settings` 的 AMD64 ELF64 + `.abc` + 静态 `aav` + 目标制备清单 SHA-256） | 全部产物确为 `EM_X86_64 (62)`，无 ARM64 或开发目录混入 |
| `C-12` | Station C 终验与收据签发 | 汇总全部 `C-01..C-12` 实测结果写入 `$P\station-c\station-c-windows-receipt.json` 并过校验器 | `unresolved_diff = 0`、`silent_fallbacks = 0`、校验 0 违例 |

### 3.2 Station C 收据格式与验签命令

收据文件 `$P\station-c\station-c-windows-receipt.json` 必须包含以下顶层字段（供 `m85_cd_windows_handoff.py --validate-c-receipt` 校验）：

```json
{
  "schema": "m85.station-c-windows-receipt/1",
  "station": "M8.5-C",
  "host_os": "windows",
  "host_arch": "x86_64",
  "target_triple": "x86_64-pc-windows-msvc",
  "auto_lang_commit": "<当前 Windows 实测的 40-hex auto-lang HEAD>",
  "default_product_impl": "RACE",
  "unresolved_diff": 0,
  "silent_fallbacks": 0,
  "session_restore_os_error_32_verified": true,
  "linux_amd64_handoff_manifest_sha256": "<C-11 产出的 64-hex SHA-256>",
  "passed": true,
  "checklist_results": {
    "C-01": { "status": "PASSED", "evidence": "..." },
    "C-02": { "status": "PASSED", "evidence": "..." },
    "C-03": { "status": "PASSED", "evidence": "..." },
    "C-04": { "status": "PASSED", "evidence": "..." },
    "C-05": { "status": "PASSED", "evidence": "..." },
    "C-06": { "status": "PASSED", "evidence": "..." },
    "C-07": { "status": "PASSED", "evidence": "..." },
    "C-08": { "status": "PASSED", "evidence": "..." },
    "C-09": { "status": "PASSED", "evidence": "..." },
    "C-10": { "status": "PASSED", "evidence": "..." },
    "C-11": { "status": "PASSED", "evidence": "..." },
    "C-12": { "status": "PASSED", "evidence": "..." }
  }
}
```

验签命令（在 Windows `auto-lang` 目录运行）：

```powershell
python -B scripts/m85_cd_windows_handoff.py --validate-c-receipt "$P\station-c\station-c-windows-receipt.json"
```

---

## 4. 第三步：执行 Station D（Windows 上 VMware Aunix x64 · `auto-os`）

> **前置条件**：仅当 Station C 全部通过并交付同版 Linux AMD64 目标制备清单与 6 应用组合（`C-11`）后启动 Station D。沿用 `auto-os` [OS-102](../../../auto-os/docs/plans/archive/102-m35-aunix-wayland-acceptance.md) 的 VMware Aunix x64 验收入口。

### 4.1 Station D 必验 9 项（`D-01`～`D-09`）

| 编号 | 核验要点 | 通过判据 |
|---|---|---|
| `D-01` | VMware Aunix x64 干净快照冷启（`cold` / `reopen` / `fresh`） | `uname -m == x86_64`，每次独立 `boot_id` |
| `D-02` | 同源 AMD64 `EM_X86_64` ELF64、动态加载器、SysV ABI、实际动态库，且输入 ARM64 ELF 受控拒绝 | `readelf -lWd` 无宿主/Spark 路径，错架构 ELF 被拒 |
| `D-03` | M4–M6 Aunix x64 语料重放、离线无开发目录消费与 SysV AMD64 FFI | 0 隐式开发目录依赖，SysV FFI 回调/清理全通 |
| `D-04` | **已登录 Wayland 会话真实交互**（补齐 Parser-021 未验项及 Station B 图形边界） | 真实 COSMIC/Wayland 窗体渲染、键鼠输入、窗口事件、关窗回收实证 |
| `D-05` | 6 款首发代表应用（`counter`/`notes`/`explorer`/`launcher`/`autoterm`/`settings`）在 Aunix x64 COSMIC 桌面实跑（核 AAC / AAV / AA2R 适用路径） | 6/6 首帧、核心业务、重开与退出清理全通 |
| `D-06` | 系统服务强制断连、状态恢复与干净重连 | 断连后重连恢复业务状态，0 孤儿进程 |
| `D-07` | 原子升级保 UTF-8 用户数据、1B 坏包激活前拒控与显式回退 | 用户数据 SHA-256 逐字节一致，坏包不覆盖良品 |
| `D-08` | M7/M8 无开发目录、无 `rustc` 的 x64 发行包独立执行与故障恢复 | 纯运行态独立通过，0 RACE 回落 |
| `D-09` | 汇总同版实测与差额写入 `$P\station-d\station-d-vmware-receipt.json` 并过校验器 | `unresolved_diff = 0`、`silent_fallbacks = 0`、校验 0 违例 |

### 4.2 Station D 收据格式与验签命令

```json
{
  "schema": "m85.station-d-vmware-receipt/1",
  "station": "M8.5-D",
  "hypervisor": "vmware",
  "guest_os": "linux",
  "guest_arch": "x86_64",
  "target_triple": "x86_64-unknown-linux-gnu",
  "auto_lang_commit": "<与 Station C 完全一致的 40-hex auto-lang HEAD>",
  "default_product_impl": "RACE",
  "wayland_logged_in_interaction_verified": true,
  "unresolved_diff": 0,
  "silent_fallbacks": 0,
  "passed": true,
  "checklist_results": {
    "D-01": { "status": "PASSED", "evidence": "..." },
    "D-02": { "status": "PASSED", "evidence": "..." },
    "D-03": { "status": "PASSED", "evidence": "..." },
    "D-04": { "status": "PASSED", "evidence": "..." },
    "D-05": { "status": "PASSED", "evidence": "..." },
    "D-06": { "status": "PASSED", "evidence": "..." },
    "D-07": { "status": "PASSED", "evidence": "..." },
    "D-08": { "status": "PASSED", "evidence": "..." },
    "D-09": { "status": "PASSED", "evidence": "..." }
  }
}
```

验签命令：

```powershell
python -B scripts/m85_cd_windows_handoff.py --validate-d-receipt "$P\station-d\station-d-vmware-receipt.json"
```

---

## 5. 第四步：交回主线启动 Station E（四站双轨联合签收；正式切换与退役后置）

Station C 与 Station D 均通过且两份收据校验 0 违例后：
1. 若 Windows/VMware 实测期间有源仓修复，先合入 `master` 并推送，按 `v06-m4-m13-platforms.md#m85` 仅对受影响的站次复验同版提交（确保 A、B、C、D 绑定同一候选版本）；
2. 将验收报告（例如 `docs/reports/m85-station-c-windows.md`、`docs/reports/m85-station-d-vmware.md`）与两份已验 JSON 收据提交推送至 `origin/master`（或提交交接 PR）；
3. 切回 Spark（或联合执行）启动 **Station E 四站双轨联合签收**：
   - 校验 A + B + C + D 四站同版收据均通过；
   - 冻结兼容 RACE 恢复标签与双轨基线校验清单；
   - 运行主线单实例 `fixed-tests.py all` 里程碑回归 → 打标 **`v0.6-M8.5`** → **放行 M9（保持 RACE 默认、保持 RACE/AACE 双轨并行，不删 RACE 与 5 份盘上手写语法源码）**；
4. **后置的正式切换与退役规程**（已由 `PLAN-1524` 沙箱预演验证，仅在 **M9+ AACE 库级、`AA2R` 转 Rust 与真实应用 `auto-ui`/`auto-os`/`auto-edit` 齐平后** 或 **v0.6 最终收官阶段里程碑**获批准时执行）：
   - 切换生产默认 `AceImplChoice::Rust → AceImplChoice::Auto` 并接通 `auto-man` 与 `SVC-13` `CS-34..37`；
   - 验证回退后物理删除日常构建/源码中的旧 RACE 主体、`project.rs`、`ace-frontend-autoparser` 与 5 份盘上手写语法源码（勾选 `auto-parser` `Parser-022` `[x] T-06`）；
   - 干净重建复测并恢复 `ACE`/`AC`/`AV`/`A2R` 产品命名。
