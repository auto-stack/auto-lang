# M8 B2 · UI/AGE 宿主与 6 款 Spark 代表应用 AACE 净仓候选实证指南

[PLAN-1512](../plans/1512-m8-b2-ui-age-host-and-spark-apps-aace-candidate.md) · [M8 基线与隔离台账](m8-candidate-inventory.md) · [M8 净仓 CLI 与离线 SDK 指南](m8-aace-cli-and-sdk.md) · [M8 专项路线图 §3](../design/strategy/v06-m8-delivery-roadmap.md#batch2) · [M3/M3.5 非首发 89 行交接](../design/strategy/v06-m3-m35-execution.md#after-m8)

> **红线与诚实边界声明**：本指南记录 **PLAN-1512（M8 B2）** 在 **Spark Linux ARM64（`aarch64-unknown-linux-gnu`）** 上对语言仓 AGE / 进程内宿主、只读隔离 `auto-ui@7628a783`（UI-295 / UI-296）及 6 款 Spark 首发代表应用（`counter`、`notes`、`explorer`、`launcher`、`autoterm`、`settings`）在 M8 净仓离线 SDK（`PLAN-1510/sdk-v1`）与最新 M8 生成式 `gen1-release`（`PLAN-1509`）上的实测结果。
> - **默认产品保持 RACE**：省略 `--ace-impl` 与 `AUTO_ACE_IMPL` 时不探测 SDK、`aace_invocations = 0`；显式 `--ace-impl=auto` 全程 `race_invocations = 0`、`project_rs_invocations = 0`。
> - **真窗与侧车边界（`M8.5-B/C/D`）**：真实 Iced / Wayland / X11 图形窗渲染、Aunix ARM64 KVM / Windows x64 / VMware Aunix x64 跨端回签以及来宾 PTY / DLL 侧车交互严格归 **M8.5-B/C/D**，本案绝不伪造真窗交互或将无头/逻辑验证冒充真窗签收。
> - **M3.5 非首发 89 行边界（2026-12-22 裁定）**：M3.5 非首发 **24** 个入口共 **89** 行（`6` 失败 + `1` 阻塞 + `82` 未验）严格排除在 M8 必过分子之外（`included_in_m8_numerator = false`），留待 M8 完成后由 `auto-os` 按当时版本另行分批规划。

---

## 1. 实测基线与只读外仓盘点

由 [m8_b2_apps_host_verify.py](../../scripts/m8_b2_apps_host_verify.py) 在 Spark Linux ARM64 实盘采集（Schema `m8.b2-apps-host-verify/1`，收据 `$P/m8-b2/b2-apps-host-report.json`，总耗时 `655.801s`）：

- **主机环境**：`aarch64-unknown-linux-gnu`（`Linux spark-805f 6.11.0-1014-nvidia aarch64` · `rustc 1.100.1 (20ddd0171 2026-11-25)`）
- **`auto-lang` 基线**：`f7943b9dbbb60bcf47f73c7def52770080bc91b3`（`Cargo.lock` SHA-256 `5cc066a37f65ab6fbdbeec9fc568a649df8c050a5d3e0a2843f5928a95e9aaaa`）
- **M8 生成式 `gen1-release`**：`$HOME/autostack/plan-artifacts/plan-1509/gen1-release`（`frontend_mode=generated-auto-av`，`handwritten_syntax_files=0`）
- **M8 净仓离线 SDK**：`$HOME/autostack/plan-artifacts/plan-1510/sdk-v1`（`sdk_version = 0.6.0-m8.1`，`sdk_digest = 2d33ca91844c6757880b4a3da26598b2d65101c4aa275ea4fafca555bf127bf7`，`validate_sdk_dir = PASS`，`m8_isolation_audit = PASS`，`73` 文件 / `0` 符号链接）

### 1.1 只读外仓源码身份（全程零修改）

| 仓库 | 访问策略 | 当前分支 | 实际 `HEAD` 提交 | `.at` 文件数 | 说明 |
|---|---|---|---|---:|---|
| `auto-ui` | 只读（隔离复验用 `auto-ui@7628a783` detached worktree） | `spark-desktop-parity`（WIP 严禁触碰） | `8909a68b721e85bf21a348e9486b166a57be5c3b`（`master`: `05c8068f511b…`；复验锁版 `7628a783df4db4a24dc2f4bf481d9e0c4078cdf1`） | `1,890` | Counter 宿主与 UI-295 / UI-296 隔离复验 |
| `auto-notes` | 只读 | `main` | `4e3d47e302b674379be4f42e65fd67621f7ecc0d` | `24` | `notes_store.at` / `fp_host.at` 草稿 FSM、冲突保留与双槽恢复 |
| `auto-explorer` | 只读 | `main` | `bf057080380a7b606ed0f5a8d4cd036f5b289c63` | `18` | `tree_util.at` / `fs_util.at` 展开树扁平化、深度钳制与冲突守卫 |
| `auto-launcher` | 只读 | `main` | `0d445a27d76a470e8c98588b3db1ad29e5eb4d9c` | `16` | `query.at` / `dispatch.at` 分层模糊排序、recency 折扣与过期代丢弃 |
| `auto-term` | 只读 | `main` | `65a115a994ef5a5a55e8d1c25320a3b2ad55e6d8` | `66` | `at/autoterm.at` `TermApp` 生命周期、视口切换与 SD-02 `cwd` 优先级 |
| `auto-os-config` | 只读 | `main` | `b319f167fe962a2cb63fc6c7991ec1e4a4743fd9` | `47` | `config_editor.at` / `autoterm_store.at` 默认配置、边界回滚与双根隔离 |

---

## 2. 阶段 1 · 语言仓 AGE 与进程内宿主套件实测（37/37 PASS）

在 M8 最新生成式 `gen1-release`（`PLAN-1509`）与纯 Auto 静态 ELF64 `aav`/`aa2r` 上全量复跑：

| 套件 | 实测结果 | 耗时 | 关键不变量 / 说明 |
|---|---|---:|---|
| `m6_inprocess_service` | **6 / 6 PASS**（0 failed） | `114.684s` | 进程内反向派发零泄漏：`live_instances = 0`、`live_owned_bytes = 0`、`external_process_spawns = 0` |
| `m4_checked_events` | **12 / 12 PASS**（0 failed） | `7.186s` | 对接 M8 `PLAN-1509` `gen1-release`（`generated-auto-av`，`handwritten_syntax_files=0`），`M4CE/1` 受检事件全绿 |
| `m7_aav_full_diff` | **9 / 9 PASS**（0 failed） | `78.377s` | 纯 Auto 静态 ELF64 `aav` 完整差分，含 AGE 多实例事件隔离、原子回滚与 CTE `EXTERNAL_CALLS = 0` |
| `m7_aa2r_full_diff` | **10 / 10 PASS**（0 failed） | `31.626s` | 纯 Auto 静态 ELF64 `aa2r` 完整差分，含 AGE 多实例离线 Rust 发射与 RAII `live = 0` |

---

## 3. 阶段 2 · 只读隔离 `auto-ui@7628a783` AGE 与组件宿主复验（UI-295 & UI-296）

在 `$P/ro-ui-b2` 挂载只读 detached worktree 组（`auto-ui@7628a783` + `auto-lang@HEAD` + `auto-down@ec81459e` + `auto-web@f5ea2536` + `auto-parser@58dfaa84`，零符号链接），接入 M8 最新 `m5-project-session`（`M5PS/1`）、`m4-checked-events`（`M4CE/1`）与 `PLAN-1509` `gen1-release`，结束在 `try/finally` 中强制卸载销毁并核验 **`leftover_worktrees = 0`**、**`lingering_processes = 0`**：

| 套件 | 宿主与轨道 | 实测结果 | 耗时 | 说明 |
|---|---|---|---:|---|
| `ui295_m6_age_session` | `age-ace-session` · UI-295 显式 AACE (`M6_AACE_UI=1`) | **8 / 8 PASS** | `67.804s` | M5PS/1 + M4CE/1 + M8 `gen1-release` 联合会话全绿 |
| `ui295_legacy_m4ce` | `age-ace-session` · UI-295 旧 M4CE 回归 (`AUTO_UI_M4_AACE=1`) | **9 / 9 PASS** + `ui290_v01` 严格加固差额已核 | `6.348s` | `ui290_v01` 前半（互换身份）PASS，后半在 `m4_aace_checked_events.rs:206` 严格命中 PLAN-1482 前移拒控 `source.session.checked-failed: producer-manifest-refused ... stripped or conflicting event preparation identity`（`auto-ui` 冻结态保留，待 `spark-desktop-parity` 合流后放宽断言接受 `checked-rejected \| checked-failed`） |
| `ui295_default_race` | `age-ace-session` · 默认 RACE 对照（清空 AACE 环境变量） | **79 / 79 PASS** | `9.899s` | 默认 RACE 零回归、零 AACE 串扰 |
| `ui296_m6_component_session` | `auto-ui-tools` · UI-296 显式 AACE (`M6_AACE_UI=1`) | **8 / 8 PASS** | `131.466s` | 组件会话与无头事件束全绿 |
| `ui296_legacy_ui291` | `auto-ui-tools` · UI-291 组件事件参数 (`M4_AACE_EVENTS=1`) | **10 / 10 PASS** | `10.935s` | 组件事件参数绑定与拒控全绿 |
| `ui296_default_race` | `auto-ui-compiler --lib` · 默认 RACE 对照 | **1231 / 1231 PASS**（2 ignored） | `36.096s` | 默认 RACE 组件编译器全绿 |

---

## 4. 阶段 3 · 6 款 Spark 首发代表应用净仓三端等价实证（6/6 PASS，零 RACE 回落）

使用净仓离线 SDK（`PLAN-1510/sdk-v1`）与 `m8-aace-cli --ace-impl=auto`，对 6 款代表应用的多模块纯 Auto 核心状态机 / 业务规则 / 排序 / 生命周期 / 配置持久化模型逐一执行全部 4 条净仓命令（`check`、`run`、`build --verify-run`、`emit-rust --cargo-build-and-run`，共 `24` 次净仓 AACE 调用），全部达到 **`aac` 静态 ELF64 退出码 == `aav` 执行结果 == `aa2r` 离线 Rust 输出值**、**`aav_live_allocs = 0`**、**`race_invocations = 0`**、**`project_rs_invocations = 0`**：

| 应用键 | 对应应用与只读源仓 | 核心业务代表场景 | `check` (`aac`) | `run` (`aav`) | `build --verify-run` (`aac` 静态 ELF64) | `emit-rust` (`aa2r` 离线 Rust) | 三端一致 & `race_invocations` |
|---|---|---|---|---|---|---|---|
| `counter` | Counter (`auto-ui@8909a68b` / `7628a783`) | 双实例事件派发（`Add`/`Tick`/`Reset`）与状态隔离 | `clean` (`6,576 B` HIR) | `i32:32` (`98` steps, `live=0`) | exit `32` (`5,200 B` static AArch64) | `value:32` (exit `0`) | **32 == 32 == 32** · `0 / 0` |
| `notes` | Notes (`auto-notes@4e3d47e3`) | `NotesStore` 草稿 7 态 FSM、冲突保留、同 `rid` 幂等与双槽恢复（SD-10/14） | `clean` (`9,413 B` HIR) | `i32:47` (`108` steps, `live=0`) | exit `47` (`5,696 B` static AArch64) | `value:47` (exit `0`) | **47 == 47 == 47** · `0 / 0` |
| `explorer` | Explorer (`auto-explorer@bf057080`) | `tree_util` 展开折叠扁平计数、深度 `<=8` 钳制与覆盖/符号链接冲突守卫 | `clean` (`8,999 B` HIR) | `i32:53` (`134` steps, `live=0`) | exit `53` (`5,952 B` static AArch64) | `value:53` (exit `0`) | **53 == 53 == 53** · `0 / 0` |
| `launcher` | Launcher (`auto-launcher@0d445a27`) | `query.at` 4 档模糊排名、同档 `recency` 折扣不跨层倒置与过期代丢弃 | `clean` (`9,241 B` HIR) | `i32:61` (`124` steps, `live=0`) | exit `61` (`6,016 B` static AArch64) | `value:61` (exit `0`) | **61 == 61 == 61** · `0 / 0` |
| `autoterm` | AutoTerm (`auto-term@65a115a9`) | `TermApp` 生命周期（`80x24<->100x30`、tick 收割、dispose `live=0`）与 SD-02 `cwd` 优先级 | `clean` (`8,942 B` HIR) | `i32:74` (`135` steps, `live=0`) | exit `74` (`6,176 B` static AArch64) | `value:74` (exit `0`) | **74 == 74 == 74** · `0 / 0` |
| `settings` | Settings (`auto-os-config@b319f167`) | Config-020 新用户默认值、越界原子回滚与 `user`/`system` 双根版本隔离 | `clean` (`7,553 B` HIR) | `i32:88` (`72` steps, `live=0`) | exit `88` (`5,688 B` static AArch64) | `value:88` (exit `0`) | **88 == 88 == 88** · `0 / 0` |

### 4.1 默认 RACE 保守对照

省略 `--ace-impl` 并指向不存在的 `--sdk-root /nonexistent/m8-b2-race-probe` 执行 `m8-aace-cli check`：
- 返回 `ace_impl = "rust"`、`origin = "default_omitted"`、`sdk_probed = false`、`aace_invocations = 0`、`race_invocations = 1`。

---

## 5. 诚实边界与分表声明

| 领域 | 是否在 M8-B2 签收 | 权威归属与依据 |
|---|---|---|
| Spark Linux ARM64 净仓 AGE/UI 宿主（`M4CE/1`、`InProcessServiceHost`、UI-295/296） | **已实证通过** | `PLAN-1512`（`b2-apps-host-report.json`，`leftover_worktrees = 0`） |
| 6 款首发代表应用核心状态机 / 业务规则 `aac`/`aav`/`aa2r` 三端等价 | **已实证通过** | `PLAN-1512`（6/6 三端一致，`race_invocations = 0`，`project_rs_invocations = 0`） |
| 真实 Iced / Wayland / X11 图形窗交互、Aunix ARM64 KVM / Windows x64 / VMware Aunix x64 跨端与来宾 PTY/DLL 侧车 | **未在本案签收（`covered_in_m8_b2 = false`）** | 严格归 **M8.5-B/C/D**（见 [平台分工 M8/M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)） |
| M3.5 非首发 **24** 入口 **89** 行（`6` 失败 + `1` 阻塞 + `82` 未验） | **不纳入 M8 必过分子（`included_in_m8_numerator = false`）** | 按 **2026-12-22** 用户裁定保留至 **M8 完成后** 由 `auto-os` 另行分批规划（见 [M3/M3.5 交接 #after-m8](../design/strategy/v06-m3-m35-execution.md#after-m8)） |

---

## 6. 一键复验命令

```bash
set -euo pipefail
P="$HOME/autostack/plan-artifacts/plan-1512"
mkdir -p "$P/tmp" "$P/m8-b2"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=4 RUSTC_WRAPPER="" CARGO_NET_OFFLINE=true

# 1. 全量三阶段实盘复验（产出 $P/m8-b2/b2-apps-host-report.json，自动销毁 $P/ro-ui-b2）
python3 -B scripts/m8_b2_apps_host_verify.py --run --out "$P/m8-b2"

# 2. 快速 Schema + 负控 + 指南一致性单测（<= 10.000s，零隐式构建）
python3 -B scripts/test_m8_b2_apps_host_verify.py

# 3. M8 依赖与隔离门禁
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```
