# M8.5 Station A 联合签收清单与 Station B（Aunix ARM64）交接手册（`SD-1519-01`）

[PLAN-1519](../plans/1519-m85-a3-dual-track-product-parity-and-station-a-freeze.md) · [PLAN-1517 双轨隔离合同 (`SD-1517-01`)](m85-dual-track-contract.md) · [PLAN-1518 矩阵台账 (`SD-1518-01`)](m85-a2-matrix-parity-ledger.md) · [M8.5 专项路线图](../design/strategy/v06-m85-delivery-roadmap.md#station-a) · [M8 联合签收清单 (`v0.6-M8`)](m8-candidate-signoff-checklist.md)

> **红线守恒声明**：Station A（`M8.5-A`，Spark Linux ARM64 · `aarch64-unknown-linux-gnu`）全部三阶段（**A1 `PLAN-1517` + A2 `PLAN-1518` + A3 `PLAN-1519`**）已全绿通过并联合签收。产品默认实现严格保持 **RACE**（`default_product_impl = "RACE"` / `AceImplChoice::Rust`，省略 `--ace-impl` 时 `sdk_probed = false`、`aace_invocations = 0`），盘上 5 份手写语法源码保持 **0 字节改动**，所有冻结产物与离线安装根保持 **0 符号链接**（`symlinks_found = 0`），只读隔离外仓挂载已全量清理（`leftover_worktrees = 0`、`lingering_processes = 0`）。正式放行下游 **Station B (`M8.5-B` · Spark Aunix ARM64 KVM/QEMU)**。

---

## 1. Station A 联合冻结总览（`m85.station-a-freeze/1`）

| 项目 | 实测冻结值 |
|---|---|
| 计划 / 规范增量 | `PLAN-1519` / `SD-1519-01`（`M8.5-A` 终章签收） |
| 目标平台与 ABI | `aarch64-unknown-linux-gnu`（AAPCS64 / `EM_AARCH64` = `183`） |
| 总签收判决与下一站 | `station_a_passed = true` · `next_station = "M8.5-B"` |
| 产品默认实现守恒 | `default_product_impl = "RACE"`（`AceImplChoice::Rust`；正式切换延至 `M8.5-E`） |
| 联合冻结清单路径 | `$HOME/autostack/plan-artifacts/plan-1519/m85-a3/station-a-freeze-manifest.json` |
| 联合冻结清单 Schema / SHA-256 | `m85.station-a-freeze/1` · `b25adcfb2940d8b05581a6cfde8e0aa94d2b4f534cec20df89e92152df35858e` |
| A3 全产品面实测报告 Schema / SHA-256 | `m85.a3-product-parity/1` · `f85f2e5dcc603622ed325b3b64086d00db04fef5ce8e733f4bda2f5881775e0b` |
| A3 6 应用双轨对等报告 Schema / SHA-256 | `m85.dual-track-parity/1` · `902d3d20d5c0458af1d29191e013cb3f271dfc0c38df3c72af440fbe06f789a4`（`m85_dual_track_gate.py` **0 违例**） |
| 冻结 ARM64 应用包 Schema / 摘要 | `m85.arm64-app-bundle/1` · `bundle_digest = dd5e9413fa5ca6f4e25451f4bc2a6e224a4ec1e78b95f1a8869841ea6605a276`（6 应用 / 30 文件 / 0 符号链接） |
| 冻结应用包清单 SHA-256 | `a14e36688cdbb949fe211caa691a53a93ca04b9f3612e6079f8a75df98686d6f` |
| 总未解差额 / 隔离与卫生 | `unresolved_diff = 0` · `symlinks_found = 0` · `leftover_worktrees = 0` · `lingering_processes = 0` · `total_wall_seconds = 749.009s` |

### A1 – A3 及上游冻结收据索引

| 阶段 / 计划 | Schema | 收据 SHA-256 / 摘要 | 关键实测结论 |
|---|---|---|---|
| **M8 冻结基线 · `PLAN-1516`** | `m8.m85-migration-freeze/1` | `0c1c804ba9e512e13297c85e2b3fd9e3b9badec5ffb5fcbb18cebe2f1cd412ce` | 跨仓 10 仓提交冻结、3 路恢复收敛、5 份手写语法零改动基准 |
| **离线 SDK · `PLAN-1510`** | `m8.aace-sdk/1`（`0.6.0-m8.1`） | `2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7` | 73 文件离线 ARM64 SDK、0 符号链接、0 隔离违例 |
| **M8.5-A1 · `PLAN-1517`** | `m85.a1-isolation-receipt/1` | `609748cdd601231a06336d6988e2aabb11e0c3dedf108461fd36118f3e23f6ed` | 8/8 往返切轨、毒化缓存隔离、1B 篡改 SDK fail-closed、0 静默回落 |
| **M8.5-A2 · `PLAN-1518`** | `m85.dual-track-parity/1` | `eba4def5e26c719fa3a4e35f44728a22a8616b18e85c217c88b973a3e1a48bb3` | 14/14 同源同预算三后端矩阵（`9 EXACT_MATCH` / `5 APPROVED_BOUNDARY` / `0 UNRESOLVED_DIFF`）+ 核心套件 + CL 752 行全对账 |
| **M8.5-A3 · `PLAN-1519`** | `m85.station-a-freeze/1` | `b25adcfb2940d8b05581a6cfde8e0aa94d2b4f534cec20df89e92152df35858e` | 全产品消费面（CLI/SDK/安装升级回退、IDE/LSP、UI/AGE/RQHost、6 首发应用双轨 6/6 `EXACT_MATCH`）+ 冻结 ARM64 应用包 |

---

## 2. Stage 1 · CLI 五命令、离线 SDK 与无源码树安装/升级/回退双轨实测（`30.296s`）

- **离线 SDK 核验**：`plan-1510/sdk-v1`（`0.6.0-m8.1`），`files_scanned = 73`、`symlinks_found = 0`、`isolation_violations = 0`。
- **同源 5 命令双轨对照**（`same_source_sha256 = adeda18af204...`，独立预期 `42`）：
  - 省略 `--ace-impl` 默认路径：`ace_impl = "rust"`、`origin = "default_omitted"`、`sdk_probed = false`、`race_invocations = 1`、`aace_invocations = 0`；
  - 显式 `--ace-impl=rust check`：`sdk_probed = false`、`aace_invocations = 0`；
  - 显式 `--ace-impl=auto` 全 5 命令：`check` (`clean`)、`run` (`i32:42`, `aav_live_allocs = 0`)、`build --verify-run` (`elf_static_aarch64 = true`, exit `42`)、`emit-rust --cargo-build-and-run` (`value:42`)、`gen-frontend --profile aac`（5/5 前端模块与离线 SDK `frontend/aac/*.at` 逐字节一致），全程 `total_race_invocations = 0`、`total_project_rs_invocations = 0`；
  - 1 字节篡改 SDK 负控（`$P/tmp/m85-a3-stage1-tampered-sdk/bin/aav`）：退出码 `2`、错误码 `aace.sdk/digest-mismatch`、`race_invocations = 0`、`project_rs_invocations = 0`、`aace_invocations = 0`；
  - 跨轨缓存毒化哨兵 `stage1-race-poison.bin`（SHA-256 `02a2d62e188f...`）全程零触碰。
- **独立无源码树安装 / 升级保数据 / 3 类损坏拒控 / 回退演练（`m8.b3-install-upgrade/1`）**：
  - 收据 SHA-256：`b9cb95a0eb58c5d3956bf83d4bb049590a4150cd3f8477d6adc561ab628ad087`（`all_passed = true`、`install_root_symlinks = 0`）；
  - `v1` (`2d33ca91844c...`) → `v2` (`973952f2709f...`) 原子升级与 `v2 -> v1` 显式回退全程保留用户数据 SHA-256 `55291a6f4cd0c377d32f9a99ea78611d2baff09e47b39f3f80bf896c805cab12`；
  - 3 类损坏升级包（`tampered_binary`、`wrong_target_x86_64`、`missing_runtime_archive`）均在激活前 fail-closed 拒控；
  - 跨版本缓存命名空间完全不相交，产品钩子 `CS-34`、`CS-35`、`CS-36`、`CS-37`、`CS-43` 只读对账通过。

---

## 3. Stage 2 · IDE/LSP 与 UI/AGE/RQHost 双轨实测（`653.437s`）

### 3.1 语言仓 IDE/LSP 与 AGE/RQHost 套件（8 套件 · **87 / 0**）

| 套件 | 通过 / 失败 | 耗时 | 关键守恒 |
|---|---:|---:|---|
| `m5_host_session` | **21 / 0** | `86.102s` | UTF-16 诊断、增量编辑、定义/悬停/符号、错代取消、重启恢复 |
| `verify_joint` | **1 / 0** | `2.482s` | `STATS sessions=0 results=0 holds=0 refs=0 rows=0 bytes=0` |
| `m6_session_consumer` | **1 / 0** | `5.623s` | 中性 `auto-host-runtime` 消费方、`zero_race_deps = true` |
| `auto_ape_lsp` | **3 / 0** | `9.083s` | `auto-ape` LSP 协议与增量服务 |
| `auto_ape_full` | **40 / 0** | `0.660s` | `auto-ape` 全量编辑器与会话单测 |
| `m6_inprocess_service` | **6 / 0** | `4.771s` | `live_instances = 0`、`live_owned_bytes = 0`、`external_process_spawns = 0` |
| `m4_checked_events` | **12 / 0** | `5.937s` | M8 `generated-auto-av` `gen1-release`（`handwritten_syntax_files = 0`） |
| `default_race_m5_ace_impl` | **3 / 0** | `4.381s` | 清净环境默认 RACE 隔离守恒 |

### 3.2 只读隔离 `auto-ui@7628a783` 双轨实测（`ro-ui-a3` · 5 worktree 创建 / 5 销毁 · `leftover_worktrees = 0`）

> `auto-ui` 主工作区（`spark-desktop-parity@8909a68b72`）全程零修改；临时只读 detached worktree 挂载目录 `ro-ui-a3` 含 `symlink_count = 0`，并在 `finally` 块中彻底卸载清理。

| 模块 | 显式 AACE 轨道（共 **60 / 0** + 1 诚实差额） | 默认 RACE 轨道（清净环境 · 共 **1,318 / 0**，`zero_aace_invocations = true`） |
|---|---|---|
| **UI-294 · `auto-lsp`** | `ui294_m6_lsp_session` **8/0** (`86.598s`) · `ui294_legacy_m4pc_ordinary` **10/0** (`13.024s`) · `ui294_legacy_m4pc_component` **7/0** (`13.550s`) | `ui294_default_race` **8/0** (`6.038s`) |
| **UI-295 · `age-ace-session`** | `ui295_m6_age_session` **8/0** (`35.227s`) · `ui295_legacy_m4ce` **9/0** 兄弟例 (`5.953s`) + `ui290_v01` 精确登记 | `ui295_default_race` **79/0** (`9.398s`) |
| **UI-296 · `auto-ui-tools` / `auto-ui-compiler`** | `ui296_m6_component_session` **8/0** (`121.164s`) · `ui296_legacy_ui291` **10/0** (`10.807s`) | `ui296_default_race` **1231/0** (`27.560s`) |

### 3.3 诚实边界与未混入项登记（零掩盖）

1. **`ui290_v01`（`PLAN-1482` 加固拒控断言差额）**：在 `auto-ui@7628a783` `crates/age-ace-session/tests/m4_aace_checked_events.rs:206` 处，`swapped()` 前半段通过，后半段篡改 `compile.manifest` 时触发 `auto-lang@04a8cebe6d (PLAN-1482)` 更严格的前移 fail-closed 拒控（`source.session.checked-failed: producer-manifest-refused producer (unlocated): stripped or conflicting event preparation identity`），而非旧断言预期的 `checked-rejected`。按只读外仓红线保留未改动，归属 `auto-ui` 在 `spark-desktop-parity` 之后对齐。
2. **M3.5 非首发 24 项 / 89 行后置边界（2026-12-22 裁定）**：`89` 行（`6 failed + 1 blocked + 82 unverified`）由 `auto-os` 在 M8 之后按新工具链单独分批立项，严格不混入 Station A 分母。
3. **跨平台诚实边界**：Spark Linux ARM64 绝不代签 **Station B（Aunix ARM64 KVM/QEMU Wayland/COSMIC）**、**Station C（Windows x64 MSVC/PE/COFF/Win64）** 或 **Station D（VMware Aunix x64）**。

---

## 4. Stage 3 · 6 款 Spark 首发代表应用双轨对等（6/6 `EXACT_MATCH`）与冻结 ARM64 应用包

所有 6 款代表应用均在相同多模块 Auto 源码（`same_source_sha256`）与相同预算（`m85-a3-spark-arm64-fuel-1000000-mem-64mib`）下实跑 **RACE（AV / Direct AC / A2R）** 与 **AACE（AAV / AAC / AA2R）** 全部三后端对：`EXACT_MATCH = 6/6`、`UNRESOLVED_DIFF = 0`、`FAIL = 0`、`max_aav_live_allocs = 0`、`total_race_invocations_on_aace = 0`、`total_project_rs_invocations_on_aace = 0`；RACE 缓存毒化哨兵 `a3-apps-race-poison.bin`（`a30ec5c91ad4...`）全程零触碰。

### 4.1 6 款代表应用双轨实测对比

| 应用 (`case_id`) | 只读来源仓 (`HEAD`) | 源码 SHA-256 | 独立预期 | RACE (AV / Direct AC / A2R) | AACE (AAV / AAC / AA2R) | 判决 |
|---|---|---|---:|---|---|---|
| **Counter** (`counter`) | `auto-ui@8909a68b72` | `6ab5a1dbfd88` | `32` | AV `32` (148.3ms) · AC `32` (237.0ms / 3,680B) · A2R `32` (284.7ms / 4,664,352B) | AAV `32` (2209.4ms / 1,982B, live=0) · AAC `32` (2229.0ms / 5,200B) · AA2R `32` (3213.0ms / 4,618,672B) | `EXACT_MATCH` |
| **Notes** (`notes`) | `auto-notes@4e3d47e302` | `2875d3247f82` | `47` | AV `47` (118.8ms) · AC `47` (235.4ms / 4,144B) · A2R `47` (295.4ms / 4,664,672B) | AAV `47` (2275.4ms / 2,992B, live=0) · AAC `47` (2263.7ms / 5,696B) · AA2R `47` (3270.6ms / 4,620,032B) | `EXACT_MATCH` |
| **Explorer** (`explorer`) | `auto-explorer@bf05708038` | `6036f783bca6` | `53` | AV `53` (144.8ms) · AC `53` (241.4ms / 4,360B) · A2R `53` (274.0ms / 4,664,736B) | AAV `53` (2253.5ms / 3,083B, live=0) · AAC `53` (2232.2ms / 5,952B) · AA2R `53` (3279.8ms / 4,620,640B) | `EXACT_MATCH` |
| **Launcher** (`launcher`) | `auto-launcher@0d445a27d7` | `c3f028292127` | `61` | AV `61` (141.9ms) · AC `61` (244.0ms / 4,440B) · A2R `61` (306.3ms / 4,665,008B) | AAV `61` (2264.2ms / 2,992B, live=0) · AAC `61` (2233.2ms / 6,016B) · AA2R `61` (3288.6ms / 4,622,248B) | `EXACT_MATCH` |
| **AutoTerm** (`autoterm`) | `auto-term@65a115a994` | `fb4dc12d9125` | `74` | AV `74` (129.8ms) · AC `74` (247.4ms / 4,648B) · A2R `74` (306.3ms / 4,666,760B) | AAV `74` (2269.8ms / 2,891B, live=0) · AAC `74` (2201.1ms / 6,176B) · AA2R `74` (3296.5ms / 4,622,200B) | `EXACT_MATCH` |
| **Settings** (`settings`) | `auto-os-config@b319f167fe` | `1974526dc386` | `88` | AV `88` (143.5ms) · AC `88` (240.1ms / 4,208B) · A2R `88` (270.7ms / 4,665,024B) | AAV `88` (2211.1ms / 2,187B, live=0) · AAC `88` (2227.2ms / 5,688B) · AA2R `88` (3197.0ms / 4,621,224B) | `EXACT_MATCH` |

### 4.2 冻结 ARM64 应用包清点（`$HOME/autostack/plan-artifacts/plan-1519/m85-a3/arm64-app-bundle/`）

全部 12 份 ELF64 均通过 `e_machine == 183 (EM_AARCH64)` 校验（全部 6 份 `.aac.elf` 均为静态 ELF64），并**直接从冻结目录以空环境 `env={}` 独立执行验真**，零源码树依赖、0 符号链接（共 30 文件，`bundle_digest = dd5e9413fa5ca6f4e25451f4bc2a6e224a4ec1e78b95f1a8869841ea6605a276`）：

| 应用 | 静态 AAC `EM_AARCH64` ELF64（大小 · SHA-256 · 独立退出码） | AA2R 原生 `EM_AARCH64` ELF64（大小 · SHA-256 · 独立输出） | Checked `.abc`（大小 · SHA-256 · `aav` 验真） |
|---|---|---|---|
| `counter` | `5,200 B` · `0f3677da6e60caa4815b5666a2292d589611931cc54f92b03994f754fa12982c` · `exit:32` | `4,618,672 B` · `63cd94f5ff1b6087133e52a594a05be4530317975aefcb36aa61aa478de0af4f` · `value:32` | `1,982 B` · `d25ef26f242d2bae25aa356a76ea1b8d0c3835163d362c68ab7ee3ea5714bea4` · `i32:32 (live=0)` |
| `notes` | `5,696 B` · `259ff63e724fc5e8287e98e93b991b184f20bbb9e784b825b58a5b10a83fa1f5` · `exit:47` | `4,620,032 B` · `a1496607552e1dfa80e421eb2bd9fc0497d3a8bfe768b6b5609c6638eecd648f` · `value:47` | `2,992 B` · `e4012b02d54235f7fddb44dee175c9dd0039e7c8dbef13aea0bc0f80f77fb076` · `i32:47 (live=0)` |
| `explorer` | `5,952 B` · `61321f5db89c6a361eb43d068f97edf920096fff6ecfa50d420643f14acd3aed` · `exit:53` | `4,620,640 B` · `a4c2ffea537e7e18634582d6c457f6ece77991d3c574684322bb49b2c657a5ad` · `value:53` | `3,083 B` · `1811266eb5981579ccb1e9bddff1fb9f655f70fd9a3444e563da63bc087b54a8` · `i32:53 (live=0)` |
| `launcher` | `6,016 B` · `6c0df7d532d454f047ca3b408ce2c9d4a796a0bc5f9f8633ee3124b5b1858c85` · `exit:61` | `4,622,248 B` · `7331f886e263ec9be11c58a8bb25728fcedfccf47aa1b84f1e3da4cf8181835a` · `value:61` | `2,992 B` · `08884e14b22524ec8a683db7fea7d4f314744dbfb2d7d57b263d26ef89d199c1` · `i32:61 (live=0)` |
| `autoterm` | `6,176 B` · `e0e371ce6f7316149baa8b6ffc0632569bbd3d585c35dcb27931eabc392f3407` · `exit:74` | `4,622,200 B` · `5683f269e7ef13bb5d767351acf27fef7db2c6e870eccf75c9974a2095b936e3` · `value:74` | `2,891 B` · `904620ec90748a2baffcfc2f2e695700ce1bb55e926cd9c45cd40028a49091c6` · `i32:74 (live=0)` |
| `settings` | `5,688 B` · `5e57ec2a7111e411e25a0e0e83465906cd4507135a6e16b60b21359ef65dbad9` · `exit:88` | `4,621,224 B` · `57a62ad47c045447e5ba01251b532122c9be5204cac009eef5847d9492e30beb` · `value:88` | `2,187 B` · `8f2639f61f08d1faa2fa726a9f902d7c7165941a3d02fe27d410b8e7b5920fa1` · `i32:88 (live=0)` |

---

## 5. 盘上 5 份手写语法源码零改动守恒（保留至 `M8.5-E`）

| 相对路径 | 字节数 | 冻结 SHA-256（与盘上实测 100% 一致） |
|---|---:|---|
| `aac/syntax/syntax_program.at` | 53,369 | `73dcd19160d78f16aa9c0fee6c390f116a69f6b204dd06d720ebb5bbe02b20bd` |
| `aac/syntax/syntax_lexer.at` | 27,295 | `1b34ab8318f1202896c895ec12986dbf8950177fa004abea9727fa69806e29fe` |
| `aac/syntax/syntax_parse.at` | 107,278 | `fc08f468f364fec3058406c075fe142fb2eec8dad9f5131a3d08d10c33b08697` |
| `aac/syntax/syntax_grammar_data.at` | 390,518 | `50aba80ebff248e5f49d2edfa44e37b80c91c4a080c40162ac820d13a9a9eae6` |
| `aac/syntax/syntax_frontend.at` | 9,540 | `e7702ba0af8cc2a6733dc1572d47074ab54e7ce6bd11dd65c0f43d69ec86b466` |

---

## 6. Station B（Aunix ARM64 KVM/QEMU）交接领取与一键复验命令

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1519"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 复验 Station A 联合冻结清单、6 应用双轨报告与本签收手册
python3 -B scripts/m85_a3_product_parity.py --validate-freeze "$P/m85-a3/station-a-freeze-manifest.json"
python3 -B scripts/m85_dual_track_gate.py --validate-parity "$P/m85-a3/a3-apps-parity.json"
python3 -B scripts/m85_a3_product_parity.py --verify-doc docs/guides/m85-station-a-signoff-and-handoff.md

# 2. 在 Aunix ARM64 KVM 来宾或干净 ARM64 环境直接脱离源码树执行冻结应用包
BUNDLE="$P/m85-a3/arm64-app-bundle"
for app in counter notes explorer launcher autoterm settings; do
  env -i "$BUNDLE/apps/$app/$app.aac.elf" || echo "$app.aac.elf exit=$?"
  env -i "$BUNDLE/apps/$app/$app.aa2r.elf"
done

# 3. 快速单元测试（<= 10.000s，零 Cargo）与全套 M8 + M8.5-A 门禁回归
python3 -B scripts/test_m85_a3_product_parity.py
python3 -B scripts/test_m85_a2_matrix_replay.py
python3 -B scripts/test_m85_dual_track_gate.py
python3 -B scripts/test_m8_c2_joint_signoff.py
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```
