# M8 B3 · 无源码树安装、跨版升级保数据、故障回退与 `CS-34..37` 实态对账指南

[PLAN-1513](../plans/1513-m8-b3-relocated-install-upgrade-rollback-and-hooks.md) · [M8 候选台账](m8-candidate-inventory.md) · [M8 A4 离线 SDK 与 CLI 指南](m8-aace-cli-and-sdk.md) · [M6 统一服务签收清单 (`SVC-13`)](m6-service-signoff-checklist.md) · [M8 专项路线图](../design/strategy/v06-m8-delivery-roadmap.md#batch2)

> **红线声明**：本指南冻结 Spark Linux ARM64（`aarch64-unknown-linux-gnu`）上 M8 脱 RACE 净仓候选的无源码树安装根布局、原子升级/回退状态机、三类坏包安装前拒控契约及 `SVC-13` 产品运行钩子（`CS-34..37`, `CS-43`）实盘对账结果。M8 全期产品默认保持 **RACE**（`default_race_preserved = true`，省略 `--ace-impl` 与 `AUTO_ACE_IMPL` 时 `aace_invocations == 0`、`sdk_probed == false`）；安装根全局守恒 **`symlinks == 0`**（使用同目录临时文件 + `fsync` + `os.replace` 原子替换 `current.json`）；全部跨仓钩子与 `auto-os` 打包核查均采用只读 `git` 检视，`sibling_repos_modified == 0`。

---

## 1. 无源码树隔离安装根布局与 Schema 合同

`scripts/m8_b3_install_upgrade_verify.py --run --out "$P/m8-b3"` 在完全脱离仓库源码树的干净目录 `$P/m8-b3/install-root` 下（最小隔离 `PATH`、`CARGO_NET_OFFLINE=true`、清空仓库路径环境变量）建立如下零符号链接目录结构：

```text
<install-root>/
├── current.json                              # Schema `m8.b3-current-pointer/1`（原子 os.replace 切换，严禁符号链接）
├── user-data/                                # 与 releases/ 和 cache/ 物理隔离的用户持久化数据目录
│   ├── notes/welcome.md                      # UTF-8 中文用户笔记（跨版升级与回退必须逐字节保真）
│   └── settings/prefs.json                   # JSON 用户配置（跨版升级与回退必须逐字节保真）
├── cache/
│   └── aace/aarch64-unknown-linux-gnu/
│       ├── v1-<v1_sdk_digest[:12]>/          # v1 独立缓存命名空间
│       └── v2-<v2_sdk_digest[:12]>/          # v2 独立缓存命名空间（与 v1 及 RACE 物理不相交）
├── race-cache-sentinel/                      # RACE 缓存哨兵目录（AACE 路径恒零写入）
└── releases/
    ├── v1/                                   # 冷装候选版本 v1（0.6.0-m8.1）
    │   ├── release-manifest.json             # Schema `m8.b3-installed-release/1`（纯相对路径）
    │   ├── cache-key.json                    # RACE/AACE 跨轨缓存隔离声明
    │   ├── sdk/                              # 重定位后的完整离线 `m8.aace-sdk/1` 工具链（0 符号链接）
    │   └── apps/
    │       ├── notes-core/
    │       │   ├── app-manifest.json         # kind = "static-elf64"
    │       │   └── bin/notes-core.elf        # 由 `m8-aace-cli --ace-impl=auto build` 产出的静态 ARM64 ELF64
    │       └── settings-core/
    │           ├── app-manifest.json         # kind = "checked-abc-aav"
    │           └── payload/s.abc             # 经受检验证的 ABC 载荷（由已安装 SDK 纯 Auto `sdk/bin/aav` 执行）
    └── v2/                                   # 升级候选版本 v2（0.6.0-m8.2，新 sdk_digest 与更新应用载荷）
        ├── release-manifest.json
        ├── cache-key.json
        ├── sdk/
        └── apps/{notes-core,settings-core}/
```

三份核心结构化 Schema 合同：
1. **`m8.b3-installed-release/1`**（`releases/<ver>/release-manifest.json`）：仅允许 POSIX 相对路径（拒绝绝对路径与 `..` 越界），绑定 `sdk_version`、`sdk_digest`、`target_triple = "aarch64-unknown-linux-gnu"`、`default_product_impl = "RACE"` 及全部已打包应用载荷（`notes-core`、`settings-core`）的字节长度与 SHA-256。
2. **`m8.b3-current-pointer/1`**（`current.json`）：以 `atomic_write_json`（同目录 `mkstemp` → `flush` + `os.fsync` → `os.replace`）更新 `generation`、`transition`（`cold_install` / `upgrade` / `rollback`）、`active_release`、`previous_release`、`sdk_digest`，全程 `symlinks == 0`。
3. **`m8.b3-install-upgrade/1`**（`$P/m8-b3/b3-install-upgrade-report.json`）：聚合 5 阶段实跑收据，并由 `validate_b3_report` 执行强 Schema 与不变量校验。

---

## 2. 原子升级、三类坏包安装前拒控与显式回退状态机

任何候选版本在修改 `current.json` 之前，必须完整通过 **静态预校验门禁**（绝不先执行未验候选二进制）：
1. `validate_release_dir(candidate_dir)`：
   - 全局 `symlinks == 0` 扫描（发现任意符号链接即报 `aace.sdk/symlink-forbidden`）；
   - `m8_sdk_package.validate_sdk_dir(candidate_dir / "sdk")`（逐文件核对 SHA-256、ELF64 `EM_AARCH64`、纯 Auto 工具静态性及 `.a` 静态归档全部成员架构）；
   - 校验 `release-manifest.json` 摘要绑定及每个应用载荷（`static-elf64` 校验 `EM_AARCH64` + 0 `PT_INTERP`/0 `PT_DYNAMIC`；`checked-abc-aav` 校验 SHA-256）；
   - 校验 `cache-key.json` 跨轨缓存隔离。
2. `m8_isolation_audit.audit_clean_closure(candidate_dir)`：强制 0 违例、0 符号链接、0 手写语法机、0 RACE crate。
3. **只有门禁全部通过**，才执行 `os.replace` 原子切换 `current.json`；任一失败即 fail-closed 退出，`current.json` 逐字节不变、已激活版本与 `user-data/` 零扰动。

三类强制损坏升级包负控矩阵（均构造 `v3-*` 候选在切换到 `v2` 后注入）：

| 损坏场景键 | 注入手法 | 预期拒控错误码 | 安装器拒控阶段 | `m8-aace-cli` 交叉核验 | 激活指针与用户数据结果 |
|---|---|---|---|---|---|
| `tampered_binary` | 翻转 `sdk/bin/aav` 末字节（1B 篡改） | `aace.sdk/digest-mismatch` | 切换 `current.json` 前 fail-closed | `rc=2`, `race_invocations=0`, `aace_invocations=0` | `current.json` 零改动（维持 `v2`），`user-data/` SHA-256 零漂移，`v2` 复跑通过 |
| `wrong_target_x86_64` | 将 `libace_collections_runtime.a` 替换为含 `EM_X86_64` 成员的合法 `ar` 归档并**重签 SHA-256 与 `sdk_digest`** | `aace.sdk/wrong-target` | 切换 `current.json` 前 fail-closed | `rc=2`, `race_invocations=0`, `aace_invocations=0` | `current.json` 零改动（维持 `v2`），`user-data/` SHA-256 零漂移，`v2` 复跑通过 |
| `missing_runtime_archive` | 删除 `sdk/lib/runtime-dev/libac_text_runtime.a` | `aace.sdk/missing-file` | 切换 `current.json` 前 fail-closed | `rc=2`, `race_invocations=0`, `aace_invocations=0` | `current.json` 零改动（维持 `v2`），`user-data/` SHA-256 零漂移，`v2` 复跑通过 |

显式回退（`v2 -> v1`）：调用 `rollback_release(install_root, "v1")` 对既有 `releases/v1` 重新执行预校验与隔离审计，随后原子 `os.replace` 将 `current.json` 从 `releases/v2` 切回 `releases/v1`（`generation = 3`, `transition = "rollback"`），`user-data/` 保持逐字节不变。

---

## 3. Spark Linux ARM64 实测收据摘要

取证命令：`python3 -B scripts/m8_b3_install_upgrade_verify.py --run --out "$P/m8-b3"`（收据文件：`$P/m8-b3/b3-install-upgrade-report.json`，总耗时 **`16.008s`**，结论 **`all_passed = true`**）。

| 验证阶段 | 关键实测指标与加密摘要 | 判定 |
|---|---|---|
| **Stage 1 · 冷装 `v1` (`0.6.0-m8.1`)** | `sdk_digest = 2d33ca91844c6757…`；`notes-core.elf`（`4,712 B`, `EM_AARCH64`, 静态 ELF64）实跑退出码 **`41`**；`settings-core` `s.abc`（`743 B`）经 SDK `bin/aav` 实跑 **`i32:101`**（`LIVE_ALLOCS=0`, `mn_coll_leaks=0`）；`m8_isolation_audit` 扫描 **`79`** 文件、**`0`** 违例、**`0`** 符号链接；写入 `user-data/notes/welcome.md`（`225 B` UTF-8 中文）与 `user-data/settings/prefs.json`（`163 B`），聚合 SHA-256 = **`55291a6f4cd0c377d32f9a99ea78611d2baff09e47b39f3f80bf896c805cab12`** | **PASS** |
| **Stage 2 · 原子升级 `v1 -> v2` (`0.6.0-m8.2`)** | `sdk_digest = 973952f2709f02e2…`（≠ `v1`）；`current.json` 原子升级至 `generation=2`；`notes-core` 实跑新值 **`52`**、`settings-core` 实跑新值 **`i32:202`**（`race_invocations=0`）；`user-data/` 聚合 SHA-256 逐字节保持 **`55291a6f4cd0c377…`**（`user_data_preserved = true`）；`v1`/`v2` 缓存命名空间物理不相交（`v1-2d33ca91844c` vs `v2-973952f2709f`），`race-cache-sentinel` 零写入 | **PASS** |
| **Stage 3 · 三类损坏包拒控** | `tampered_binary`（`aace.sdk/digest-mismatch`）、`wrong_target_x86_64`（`aace.sdk/wrong-target`）、`missing_runtime_archive`（`aace.sdk/missing-file`）**3/3** 于激活前 fail-closed 拒绝，CLI 交叉验证均 `rc=2`、`race_invocations=0`、`aace_invocations=0`；每次拒控后 `current.json` 维持 `v2`、`user-data/` SHA-256 零变化、`v2` 应用复跑全通过 | **PASS** |
| **Stage 4 · 显式回退 `v2 -> v1` + 默认 RACE** | `current.json` 原子回退至 `v1`（`generation=3`）；`notes-core` 复跑 **`41`**、`settings-core` 复跑 **`i32:101`**；`user-data/` SHA-256 仍精确为 **`55291a6f4cd0c377…`**；安装根全局 `symlinks_count = 0`。省略 `--ace-impl` 调 `m8-aace-cli check`（配不存在 `--sdk-root`）返回 `ace_impl="rust"`, `origin="default_omitted"`, `race_invocations=1`, `aace_invocations=0`, `sdk_probed=false`（**`default_race_preserved = true`**） | **PASS** |
| **Stage 5 · 只读 `CS-34..37` 与 `auto-os` 对账** | 只读 `git` 扫描 `auto-lang@f7943b9dbb`、`auto-ui@master(05c8068f)` & `7628a783`、`auto-man@599270eb`、`auto-os@main(5c9024a8)` & `v0.6-M3.5(c748e1d0)`，外仓修改数 `sibling_repos_modified = 0`，5/5 `SVC-13` 钩子实存调用点与处置策略全部落盘 | **PASS** |

---

## 4. `SVC-13` 产品运行钩子（`CS-34..37` 与 `CS-43`）跨仓只读实态对账表

所有外仓检索均通过只读 `git grep` / `git show` 面向固定提交执行，**绝不触碰 `auto-ui` / `auto-os` 的 `spark-desktop-parity` WIP 工作树**，也不提前删除任何钩子或改动 `auto-man` 默认入口：

| 钩子 ID | 所属服务 | 权威符号位置（`auto-lang`） | 跨仓实存调用点（只读实测） | M8 保留状态与理由 | M8.5-E 切换处置路径 |
|---|---|---|---|---|---|
| **`CS-34`** | `SVC-13` | `crates/auto-ace-session/src/lib.rs:252` (`pub fn install_ace_session_host(`) | `auto-lang`: `crates/ace-session-host/src/lib.rs:1898,1920`、`crates/ace-session-host/src/bin/av-repl.rs:22` | **保留（`retained_race_product_hook`, `removed_in_m8 = false`）**：支撑默认 RACE 产品线的会话宿主与 `av-repl` 注册入口，M8 期间严禁删改 | M8.5 接入 `AceImplChoice` 双轨路由；M8.5-E 切换完成后退役 RACE 专用全局单例 |
| **`CS-35`** | `SVC-13` | `crates/auto-playground/src/ace_runtime.rs:34` (`install_session_host(`) | `auto-lang`: `crates/auto-playground/src/ace_runtime.rs:34`（调用 `auto_lang_ace_host::session_bridge::install_session_host`） | **保留（`retained_race_product_hook`, `removed_in_m8 = false`）**：保障默认 RACE Playground 零回归 | M8.5 接入 `AceImplChoice` 双轨；M8.5-E 切至 AACE 默认并移除 RACE 路径 |
| **`CS-36`** | `SVC-13` | `crates/auto-host-runtime/src/lib.rs:53` (`inventory::collect!(UiCompatInstaller);`) 与 `runtime_globals.rs:169` (`pub struct UiCompatInstaller`) | `auto-ui@master` (`05c8068f`) 及 `auto-ui@7628a783`: **`crates/auto-ui-runtime/src/lib.rs:205`** (`inventory::submit!(auto_host_runtime::UiCompatInstaller(plan900_ui_compat_install));`) | **保留待判（`retained_pending_m85_reconciliation`, `removed_in_m8 = false`）**：外仓 `auto-ui-runtime` 活跃提交的 UI 产品 SDK 兼容钩子，M8 严禁误删 | M8.5 与 `auto-ui` 联合剥离对 RACE 的依赖或收编为中性 UI 宿主钩子，再进入 M8.5-E 物理删码 |
| **`CS-37`** | `SVC-13` | `crates/auto-host-runtime/src/host_runtime/backend_abi.rs:49` (`pub fn load_backend_cdylib`) | `auto-ui@master` (`05c8068f`) 及 `auto-ui@7628a783`: **`crates/auto-ui-tools/src/run_vm.rs:1398`** (`auto_host_runtime::host_runtime::backend_abi::load_backend_cdylib(`) | **保留待判（`retained_pending_m85_reconciliation`, `removed_in_m8 = false`）**：外仓 `auto-ui-tools` 运行期外部后端 cdylib 实存调用点，M8 严禁误删 | M8.5 结合 AutoABI (`SVC-12`) 与 AACE 静态/原生后端装载方案对账定案，确保 M8.5-E 不破坏外仓宿主 |
| **`CS-43`** | `SVC-13` | `crates/auto-host-runtime/src/ace_impl.rs:40,290` (`pub enum AceImplChoice`, `parse_ace_impl_with_env`) | `auto-lang`: `m8-aace-cli.rs:2282`、`m5-ace-impl.rs:1778`；`auto-ui@master`: `age-ace-session/src/m6_session.rs`、`auto-lsp/src/m5_session.rs`、`auto-ui-tools/src/m6_component_session.rs`；**`auto-man@599270eb`：`0` 处引用**（仅消费中性 `auto-host-runtime` 与可选 `ace-candidate`） | **启用中（`active_neutral_selector`, 默认 `AceImplChoice::Rust` = RACE）**：M8 唯一中性实现选择门面，确保默认 RACE 与显式 `--ace-impl=auto` 严格隔离 | M8.5 将 `--ace-impl` 接入 `auto-man` 产品 CLI；M8.5-E 跨端签收后将默认值由 `Rust`（RACE）切换为 `Auto`（AACE） |

---

## 5. 只读 `auto-os` 宿主打包对齐与 M8.5-B/D/E 交接边界

对 `auto-os@main`（`5c9024a85b4b68dd72dfc2300c05fdf8eba029d1`，标签 `v0.6-M3.5 = c748e1d066`）的只读检视确认了以下既有打包契约：
- **`apps.manifest`**（`11,761 B`）与 **`apps.pins.json`**（`7,014 B`, `autoos-app-pins/1`）：登记应用仓库、启动模式与提交固定点。
- **`scripts/m35_release_candidate.py`**（`auto.os-h2/1`）与 **`scripts/prepare_m35_release.py`**（`auto.aunix-batch-manifest/1`）：明确强制 `not path.is_symlink()` 与「检查候选文件期间绝不执行候选二进制（Never execute a candidate while checking its files）」，布局对应 `share/autoos`、`libexec/autoos/tools-checked-av`、`bin/ui-desktop`。
- **`scripts/prepare_arm64_guest.py`**（`auto-os/arm64-guest-bundle-manifest/1`）：面向 Aunix ARM64 来宾机打包，区分 `spark-to-aunix-arm64-target` 与 `spark-arm64-dev` 构建类型及 `app`/`tool`/`service`/`sidecar` 工件类。
- **`host/desktop/Cargo.toml`**：已依赖中性 `auto-host-runtime`，可选特性 `ace-min = ["dep:auto-lang-ace-host", "auto-ui-runtime/ace-bridge"]` 默认关闭。

**M8 → M8.5 交接边界**：
- **M8.5-B（Aunix ARM64 KVM 来宾实装）**：直接复用本指南冻结的 `install-root/{releases/<ver>/{sdk,apps},current.json,user-data}` 无源码树零符号链接布局作为 `auto-os/arm64-guest-bundle-manifest/1` 的载荷模板，在 KVM 来宾机内实测冷装、升级与回退。
- **M8.5-D（VMware Aunix x64 来宾实装）**：以同一原子指针与预校验状态机切换至 `x86_64-unknown-linux-gnu` / `EM_X86_64` 目标包（并对称验证 `EM_AARCH64` 错目标拒控）。
- **M8.5-E（产品默认切换与 RACE 退役）**：在完成 `auto-man` `--ace-impl` 接线与 `CS-34..37` 外仓迁移后，翻转 `AceImplChoice` 默认值并物理移除主仓 RACE 与手写语法机。

---

## 6. 一键复验命令

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1513"
mkdir -p "$P/tmp" "$P/m8-b3"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. Spark ARM64 全 5 阶段实跑（无源码树安装、升级保数据、3 类坏包拒控、回退、默认 RACE 与 CS-34..37 对账）
python3 -B scripts/m8_b3_install_upgrade_verify.py --run --out "$P/m8-b3"

# 2. 快速单元测试与负控套件（<= 10.000s，零隐式构建）
python3 -B scripts/test_m8_b3_install_upgrade_verify.py

# 3. M8 依赖与隔离门禁
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```
