# M8.5-CDE · Windows x64 / VMware Aunix x64 一键交接手册与 Station E 隔离沙箱切换预演报告（`SD-1524-01`）

[PLAN-1524](../plans/1524-m85-cde-windows-handoff-kit-and-station-e-cutover-rehearsal.md) · [M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-cd) · [M8.5 平台分工](../design/strategy/v06-m4-m13-platforms.md#m85) · [Station A 签收清单](m85-station-a-signoff-and-handoff.md) · [Station B KVM 实测报告](m85-station-b-kvm-verification.md)

> **平台诚实红线与主线守恒声明**：
> - **Spark Linux ARM64 严禁代签 Station C 或 Station D**：`station_c_status = PENDING_WINDOWS_X64_HOST`、`station_d_status = PENDING_VMWARE_AUNIX_X64_HOST`、`spark_self_sign_forbidden = true`、`master_cutover_gate = REQUIRES_A_B_C_D_PASS_OR_EXPLICIT_USER_WAIVER`。
> - **`master` 默认实现与盘上手写语法源码 100% 守恒**：在收到真实 Windows x64（Station C）与 VMware Aunix x64（Station D）同版通过收据（或用户显式书面豁免）前，`master` 保持 `AceImplChoice::Rust`（RACE）为默认，5 份盘上手写语法源码保持 **0 字节改动**。
> - **Station E 全流程隔离沙箱预演已 100% 实证通过**：在独立丢弃克隆沙箱中完成 `AceImplChoice::Rust → AceImplChoice::Auto` 切换、显式 `--ace-impl=rust` 回退、**物理删除全部 5 份盘上手写语法源码**（实证 `Parser-022` T-06 可行性）、默认省略 `--ace-impl` 跑通全部 5 命令与 6 款首发代表应用及两项 fail-closed 负控，并在 `finally` 中彻底销毁沙箱（`sandbox_cleaned_up = true`、`leftover_worktrees = 0`、`symlinks_found = 0`）。

---

## 1. 交付总览与实时收据索引（`PLAN-1524` · `SD-1524-01`）

| 产物 / 驱动 | Schema / 路径 | SHA-256 / 关键结论 |
|---|---|---|
| **Windows C/D 交接清单** | `m85.windows-cd-handoff/1` · `/home/zpm/autostack/plan-artifacts/plan-1524/m85-cd/windows-cd-handoff-manifest.json` | `4ee156e572e189b377525828d3931397da83cbebba5bacb5af48176ef80e260a`（`28,539 B`，10+1 仓冻结，C=12 项，D=9 项，0 符号链接） |
| **Station E 沙箱预演收据** | `m85.station-e-rehearsal/1` · `/home/zpm/autostack/plan-artifacts/plan-1524/m85-e/station-e-rehearsal-receipt.json` | `2de3f050da00e785564eaaa1662855f3c0a92d5900cd1c3dfba2042696b6e145`（`12,971 B`，`passed = true`，`wall = 131.507s`，0 符号链接） |
| **C/D 交接与反代签门禁驱动** | [m85_cd_windows_handoff.py](../../scripts/m85_cd_windows_handoff.py) | 支持 `--emit`、`--validate-handoff`、`--validate-c-receipt`、`--validate-d-receipt` |
| **Station E 沙箱预演驱动** | [m85_e_cutover_rehearsal.py](../../scripts/m85_e_cutover_rehearsal.py) | 支持 `--run`、`--validate`、`--verify-doc` |
| **快速单测与负控门禁** | [test_m85_cde_readiness.py](../../scripts/test_m85_cde_readiness.py) | `<= 10.000s`，零 Cargo/沙箱调用，覆盖 C/D 反代签 + E 负控 + 文档篡改拒控 |

---

## 2. 跨仓 10+1 冻结提交与上游 Spark 收据链

### 2.1 Git 可领取的 10 仓冻结基线（+ `auto-os-distro`）

| 仓库 | 冻结引用 | 冻结提交 | `Cargo.lock` SHA-256 | 角色 |
|---|---|---|---|---|
| `auto-lang` | `plan-1524-dev` / `master` | `4c57dffa3673c3cc6d1f7c06486ea8c99c7fd8a9`（M8 基线 `b6c54dd156`） | `5cc066a37f65ab6fbdbeec9fc568a649df8c050a5d3e0a2843f5928a95e9aaaa` | 主语言 / 编译器 / 运行时仓（标签 `v0.6-M8`=`ce14f1e7b9`, `v0.6-M7`=`ec0e41fe15`） |
| `auto-parser` | `main` | `d167ed8917f17a4be2f564573f60f3f341b82021` | `e33f47a62a0d4be5f1cfaf0cabdb25ee9507015da83c0143189a8848b6eca640` | 纯 Auto 语法编译器与 5 模块前端生成器（`Parser-022`） |
| `auto-ui` | `master` | `05c8068f511bc04f9109745adcf9a6f2451b6116` | `c2ce1706a37b78580a0d25e76cccb483416e71998f55fda7c6b8ddd0c0906c82` | UI / AGE / LSP 宿主仓（WIP 分支隔离未混入） |
| `auto-man` | `master` | `599270eb59ebb91496cabc829ef39daa451a41d1` | `3053ae6ce92f118c2dba64be7ebdc42f078854fcd83f7a1dbb29037db8619c08` | 产品 CLI 与包管理钩子仓 |
| `auto-os` | `main` | `5c9024a85b4b68dd72dfc2300c05fdf8eba029d1` | `e41994c74429917d4e6fbabbef5b85498369c89d41a2346e2459de4e7f4a06d1` | AutoOS 桌面与发行包仓（WIP 分支隔离未混入） |
| `auto-notes` | `main` | `4e3d47e302b674379be4f42e65fd67621f7ecc0d` | `null` | 首发代表应用（Notes） |
| `auto-explorer` | `main` | `bf057080380a7b606ed0f5a8d4cd036f5b289c63` | `null` | 首发代表应用（Explorer） |
| `auto-launcher` | `main` | `0d445a27d76a470e8c98588b3db1ad29e5eb4d9c` | `null` | 首发代表应用（Launcher） |
| `auto-term` | `main` | `65a115a994ef5a5a55e8d1c25320a3b2ad55e6d8` | `7fc636da91df3a0bcff49b56c0d2698bf6e719a86a358d04776daa6fcdeffb49` | 首发代表应用（AutoTerm） |
| `auto-os-config` | `main` | `b319f167fe962a2cb63fc6c7991ec1e4a4743fd9` | `null` | 首发代表应用（Settings / Config） |
| `auto-os-distro`（附加） | `main` | `dba24061a43167282bab081dcd9df4dbc1520aab` | `null` | Station B 锁定的 Aunix 发行版包装仓 |

### 2.2 已验证的 Spark 上游收据 SHA-256 链（8 份全验通过）

| 阶段 / 计划 | Schema | 收据 SHA-256 | 补充摘要 |
|---|---|---|---|
| **M8-C1 · `PLAN-1515`** | `m8.three-path-recovery/1` | `83d2b79ed62ed99cdaf6be6ad71677a0384b4ffe6fa8eee1b43766d42379f727` | 三路恢复全通 |
| **M8-C2 · `PLAN-1516`** | `m8.m85-migration-freeze/1` | `0c1c804ba9e512e13297c85e2b3fd9e3b9badec5ffb5fcbb18cebe2f1cd412ce` | M8 跨仓迁移冻结基线 |
| **M8-A4 · `PLAN-1510`** | `m8.aace-sdk/1` | `ed24607fd9ba26e3808c8b1ee4abce67ee95211d36bc42c20461fe10d15ce447` | `sdk_digest = 2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`（`0.6.0-m8.1`） |
| **M8.5-A1 · `PLAN-1517`** | `m85.a1-isolation-receipt/1` | `609748cdd601231a06336d6988e2aabb11e0c3dedf108461fd36118f3e23f6ed` | 8/8 往返切轨零串扰 |
| **M8.5-A2 · `PLAN-1518`** | `m85.dual-track-parity/1` | `eba4def5e26c719fa3a4e35f44728a22a8616b18e85c217c88b973a3e1a48bb3` | 14/14 三后端同源矩阵 0 未解差额 |
| **M8.5-A3 · `PLAN-1519`** | `m85.station-a-freeze/1` | `b25adcfb2940d8b05581a6cfde8e0aa94d2b4f534cec20df89e92152df35858e` | Station A 联合签收通过 |
| **M8.5-A3 应用包 · `PLAN-1519`** | `m85.arm64-app-bundle/1` | `a14e36688cdbb949fe211caa691a53a93ca04b9f3612e6079f8a75df98686d6f` | `bundle_digest = dd5e9413fa5ca6f4e25451f4bc2a6e224a4ec1e78b95f1a8869841ea6605a276`（30 文件 / 6 应用） |
| **M8.5-B · `PLAN-1523`** | `m85.station-b-kvm-receipt/1` | `454c9fd1a24d9f224a861f3269561b6bedb4760a8386f9cf6924f5671c80cc81` | 真实 KVM ARM64 3 轮启动 + 18/18 应用 + OS-112 重核 |

---

## 3. Windows x64（Station C）& VMware Aunix x64（Station D）交接核查表与反代签门禁

### 3.1 Station C（Windows x64 · `m85.station-c-windows-receipt/1` · 12 项必检）

> **当前状态**：`PENDING_WINDOWS_X64_HOST`（必须在真实 Windows x64 物理/宿主环境实跑；Spark Linux `aarch64` 代签触发 `M85_CD_WRONG_HOST_PLATFORM` 拒控）。

| 项 | 覆盖范围 | 必验要点 |
|---|---|---|
| `C-01` | M5 / M8 / M8.5-C | 保持 RACE 默认 + 显式 `--ace-impl=auto` 双轨对照与缓存隔离 |
| `C-02` | M5 / M6 / M8.5-C | MSVC / PE / COFF / DLL / Win64 ABI，且同架构 Linux x86_64 ELF 受控拒绝 |
| `C-03` | M7 / M8 / M8.5-C | Windows 原生三代固定点与三路恢复 |
| `C-04` | M4 / M8.5-C | `checked_events` 12/12 + `lsp_cli_roundtrip_971` + CRLF 换行定位与 Windows 路径 |
| `C-05` | M5 / M8.5-C | Windows SDK、插件更新回退及未声明依赖 / 错宿主工具拒控 |
| `C-06` | M6 / M8.5-C | Win64 传参、返回值、DLL 动态装载、回调与异步取消/释放 |
| `C-07` | M7 / M8.5-C | Windows 种子、前端重生成、PE 固定点与 Rust 快照恢复（含 1143 去向） |
| `C-08` | M8 / M8.5-C | Windows 双轨产品安装、升级保数据、坏包拒控与回退 |
| `C-09` | Parser-021 / M8.5-C | 复核 `session_restore.rs:476` 清理时文件句柄占用（OS error 32） |
| `C-10` | M4 / M8 / M8.5-C | 真实 Windows 桌面（`auto-ui` / AGE / RQHost）与 IDE/LSP 双轨实测 |
| `C-11` | M8.5-C → M8.5-D | 输出同版 `x86_64-unknown-linux-gnu` 目标制备清单与 6 应用组合交 Station D |
| `C-12` | M8.5-C | `unresolved_diff = 0`、`silent_fallbacks = 0`，签署并校验 `m85.station-c-windows-receipt/1` |

### 3.2 Station D（VMware Aunix x64 · `m85.station-d-vmware-receipt/1` · 9 项必检）

> **当前状态**：`PENDING_VMWARE_AUNIX_X64_HOST`（必须在 Windows VMware Aunix x64 来宾实跑；Spark ARM64 KVM 代签触发 `M85_CD_WRONG_GUEST_PLATFORM` 拒控）。

| 项 | 覆盖范围 | 必验要点 |
|---|---|---|
| `D-01` | M8.5-D | VMware Aunix x64 干净快照冷启，`uname -m == x86_64` 与独立 `boot_id` |
| `D-02` | M5 / M6 / M8.5-D | AMD64 `EM_X86_64` ELF64、动态加载器、SysV ABI、实际库，且拒控 ARM64 ELF |
| `D-03` | M4–M6 / M8.5-D | x64 语料重放、离线消费隔离（无 Spark 开发目录）与 SysV AMD64 FFI |
| `D-04` | M4 / Parser-021 / M8.5-D | 已登录 Wayland 会话真交互（补齐 021 与 Station B 图形边界） |
| `D-05` | M8 / M8.5-D | COSMIC x64 桌面与 6 款首发应用（`counter`/`notes`/`explorer`/`launcher`/`autoterm`/`settings`） |
| `D-06` | M8.5-D | 系统服务强制断连、状态恢复与干净重连（0 孤儿进程） |
| `D-07` | M8 / M8.5-D | 原子升级保 UTF-8 用户数据、坏包激活前拒控与显式回退 |
| `D-08` | M7 / M8 / M8.5-D | 无开发目录 / 无 `rustc` x64 发行包独立执行与故障恢复 |
| `D-09` | M8.5-D → M8.5-E | 输出同版差额台账并校验 `m85.station-d-vmware-receipt/1` 交 Station E |

### 3.3 反代签校验命令（Windows / Linux 跨平台 Python 3 标准库）

```bash
# 1. 校验交接冻结包（0 违例）
python3 -B scripts/m85_cd_windows_handoff.py --validate-handoff "$P/m85-cd/windows-cd-handoff-manifest.json"

# 2. 收到真实 Windows x64 产出的 Station C 收据后验签（Spark linux/aarch64 必触发 M85_CD_WRONG_HOST_PLATFORM）
python3 -B scripts/m85_cd_windows_handoff.py --validate-c-receipt <station-c-windows-receipt.json> --handoff "$P/m85-cd/windows-cd-handoff-manifest.json"

# 3. 收到真实 VMware Aunix x64 产出的 Station D 收据后验签（Spark ARM64 KVM 必触发 M85_CD_WRONG_GUEST_PLATFORM）
python3 -B scripts/m85_cd_windows_handoff.py --validate-d-receipt <station-d-vmware-receipt.json> --handoff "$P/m85-cd/windows-cd-handoff-manifest.json"
```

---

## 4. Station E 隔离沙箱切换、回退与物理退役全流程实测预演（`m85.station-e-rehearsal/1`）

### 4.1 五阶段实测总览（总耗时 `131.507s`，沙箱彻底销毁，主线零改动）

| 阶段 | 执行内容 | 实测结果 |
|---|---|---|
| **Phase 1 · 预演前主线守恒与上游校验** | 校验真实工作区默认为 `AceImplChoice::Rust`、5/5 手写语法 SHA-256 守恒，并现场验证 `PLAN-1515` 三路恢复、`PLAN-1519` Station A 与 `PLAN-1523` Station B 收据 | **PASS**（全部上游收据 0 违例，`v0.6-M8` / `v0.6-M7` 恢复标签就绪） |
| **Phase 2 · 创建隔离丢弃沙箱** | `git clone --local --no-hardlinks` 至 `$P/tmp/sandbox-e-repo`（`3.248s`，`HEAD == 4c57dffa36`），构建输出隔离至 `$P/tmp/sandbox-e-target` | **PASS**（与真实工作区及 `.git/worktrees` 零耦合） |
| **Phase 3 · 沙箱切换 `RACE → AACE` 与回退实测** | 仅在沙箱修改 `ace_impl.rs` 将默认切换为 `AceImplChoice::Auto` 并同步 `m8-aace-cli.rs`；离线编译并运行 `auto-host-runtime` 单测（`ace_impl` **6/0**、`aace_cli` **5/0**）；**省略 `--ace-impl`** 实跑全 5 命令（`check` clean、`run` `i32:42` `live=0`、`build --verify-run` 静态 ARM64 ELF `4,320 B` `exit=42`、`emit-rust` `value:42`、`gen-frontend` 5 模块）且全部 `origin = default_omitted`、`ace_impl = auto`、`race_invocations = 0`、`project_rs_invocations = 0`；同时实测显式回退 `--ace-impl=rust check`（`origin = cli_flag`、`sdk_probed = false`、`aace_invocations = 0`、`race_invocations = 1`）并只读盘点 `SVC-13` `CS-34..37` 与 `auto-man` 5 份切换文件清单 | **PASS**（`96.906s`） |
| **Phase 4 · 物理删除 5 份盘上手写语法源码后干净重建复测** | 仅在沙箱物理 `unlink` 全部 5 份盘上手写语法源码（`sandbox_handwritten_deleted_count = 5`、`sandbox_handwritten_remaining = 0`）；`aace-module-dependencies.py --check --check-m8-isolation` 依然通过；`ace_impl` 单测 **6/0**；默认省略 `--ace-impl` 实跑全部 6 款首发代表应用 + 2 项 fail-closed 负控 | **PASS**（`30.910s`，实证 `Parser-022` T-06 删码安全） |
| **Phase 5 · 沙箱销毁与主线完整性复证** | `finally` 块彻底删除 `$P/tmp/sandbox-e-repo` 与临时目录；复验 `sandbox_cleaned_up = true`、`leftover_worktrees = 0`、`master_still_race_default = true`、`master_handwritten_intact = true`（5/5）、`git diff aac/syntax/ crates/auto-host-runtime/` 为空、`symlinks_found = 0` | **PASS** |

### 4.2 Phase 4 · 物理删除 5 份手写语法源码后的 6 款代表应用默认 AACE 实测

以下 6 款应用均在**已物理删除 `aac/syntax/syntax_{program,lexer,parse,grammar_data,frontend}.at` 的沙箱**中、**省略 `--ace-impl`（零 CLI/环境变量指定）**下直接以默认 AACE 运行，生成的静态 ARM64 ELF64 SHA-256 与 Station A 冻结应用包 **100% 逐字节一致**：

| 应用 | 独立预期 | 默认 AACE `run`（`aav` · `origin = default_omitted`） | 默认 AACE `build --verify-run`（静态 `EM_AARCH64` ELF64） | `race_invocations` / `project_rs_invocations` |
|---|---:|---|---|---:|
| `counter` | `32` | `i32:32` · `steps=98` · `LIVE_ALLOCS=0` | `5,200 B` · `0f3677da6e60…` · `exit=32` | `0 / 0` |
| `notes` | `47` | `i32:47` · `steps=108` · `LIVE_ALLOCS=0` | `5,696 B` · `259ff63e724f…` · `exit=47` | `0 / 0` |
| `explorer` | `53` | `i32:53` · `steps=134` · `LIVE_ALLOCS=0` | `5,952 B` · `61321f5db89c…` · `exit=53` | `0 / 0` |
| `launcher` | `61` | `i32:61` · `steps=124` · `LIVE_ALLOCS=0` | `6,016 B` · `6c0df7d532d4…` · `exit=61` | `0 / 0` |
| `autoterm` | `74` | `i32:74` · `steps=135` · `LIVE_ALLOCS=0` | `6,176 B` · `e0e371ce6f73…` · `exit=74` | `0 / 0` |
| `settings` | `88` | `i32:88` · `steps=72` · `LIVE_ALLOCS=0` | `5,688 B` · `5e57ec2a7111…` · `exit=88` | `0 / 0` |

### 4.3 Phase 4 · 物理删码后 Fail-Closed 负控（省略 `--ace-impl`，零静默回落）

| 负控场景 | 退出码 | `ok` | `origin` / `ace_impl` | 命名错误码 | `race_invocations` / `silent_fallback` |
|---|---:|---|---|---|---|
| 缺失 SDK 根目录（`--sdk-root .../nonexistent-sdk-root-m85e`） | `2` | `false` | `default_omitted` / `auto` | `aace.sdk/missing-root` | `0` / `false` |
| 1 字节篡改 SDK（翻转 `bin/aav` 末字节） | `2` | `false` | `default_omitted` / `auto` | `aace.sdk/digest-mismatch` | `0` / `false` |

### 4.4 只读 `SVC-13`（`CS-34`、`CS-35`、`CS-36`、`CS-37`、`CS-43`）与 `auto-man` 正式切换清单

正式 Station E 切换时同步落地的跨仓只读盘点项（`auto-man@599270eb59`）：
- `SVC-13` 钩子：`CS-34`（`install_ace_session_host`）、`CS-35`（`auto-playground::ace_runtime::install_session_host`）、`CS-36`（`UiCompatInstaller`）、`CS-37`（`load_backend_cdylib`）、`CS-43`（`AceImplChoice` 切换默认 `Rust → Auto`）。
- `auto-man` 待切换文件：`crates/auto/Cargo.toml`（67 行）、`crates/auto/src/cli_spec.rs`（940 行）、`crates/auto/src/main.rs`（1,378 行）、`crates/auto/src/cmd_run.rs`（808 行）、`crates/auto/src/ace_candidate.rs`（1,464 行）。

---

## 5. 主线盘上 5 份手写语法源码零改动守恒证明

在完成上述沙箱物理删码预演后，真实工作区全部 5 份盘上手写语法源码与 `AceImplChoice::Rust` 默认实现 **0 字节未变**：
- `aac/syntax/syntax_program.at`（`73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd`）
- `aac/syntax/syntax_lexer.at`（`1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe`）
- `aac/syntax/syntax_parse.at`（`fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697`）
- `aac/syntax/syntax_grammar_data.at`（`50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6`）
- `aac/syntax/syntax_frontend.at`（`e7702ba0af8cc2a6733dc1572d47074ab54e7ce6bd11dd65c0f43d69ec86b466`）

### 一键复验命令

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1524"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

python3 -B scripts/m85_cd_windows_handoff.py --emit --out "$P/m85-cd"
python3 -B scripts/m85_cd_windows_handoff.py --validate-handoff "$P/m85-cd/windows-cd-handoff-manifest.json"
python3 -B scripts/m85_e_cutover_rehearsal.py --run --out "$P/m85-e"
python3 -B scripts/m85_e_cutover_rehearsal.py --validate "$P/m85-e/station-e-rehearsal-receipt.json"
python3 -B scripts/m85_e_cutover_rehearsal.py --verify-doc docs/guides/m85-windows-cd-handoff-and-e-rehearsal.md
python3 -B scripts/test_m85_cde_readiness.py
```
