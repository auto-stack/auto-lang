# ACE M2-B 旧链退役与 M2 最终签章规范（PLAN-987）

- **状态**：landed（PLAN-987 FINAL，2026-12-07）
- **前置基线**：[PLAN-985](../../plans/archive/985-ace-m2-certification.md)（`m2-certification.md`）与 [PLAN-986](../../plans/archive/986-ace-m2-release.md)（`m2-release.md`，`152 landed / 10 pending / 0 inflight`）

## 1. 四仓退役与默认切换清单（SD-01 / SD-RELEASE-WAVES）

| 仓库 | 分支 / 范围 | 关键退役与切换动作 |
|---|---|---|
| `auto-lang` | `plan-987-dev` | 从根 `Cargo.toml` 移除并 `git rm -r crates/auto-vm`；移除 `scripts/test-groups.toml` `auto-vm` 组；新增 `experimental/ace/crates/m2-build/tests/retirement_gate_987.rs`（5/5 PASS，`3.40s`）；同源重编 `ac_text_runtime.lib` 与 `ace_collections_runtime.lib` 及 `ac-build.exe` |
| `auto-man` | `plan-987-dev` | `crates/auto/Cargo.toml` 将 `ace-candidate` 纳入 `default` 特性；`auto-man-runtime/src/asset.rs` 移除 `AutoInterpreter`（关闭 `A-11`）；`template_engine.rs` 默认启用 ACE 模板配置；`cmd_trans.rs` 默认拒绝延迟目标 `gd`/`tscn`/`godot`；无额外特性重编 `auto.exe`（`D27C3D290EB62E1D9FE57D50A7DB8A17A8E37BF8C94793A46E0E146D294EA9D8`）并通过 `--all-features` check |
| `auto-musk` | `plan-987-dev` | `git rm backend/crates/musk/src/vm_backend.rs`，移除 `lib.rs` 模块导出，`main.rs` 对 `MUSK_BACKEND=vm` 输出具名拒绝 `musk.backend/vm-retired`（关闭 `D-984-10` A02） |
| `auto-ui` | `plan-987-dev` | `git rm -r experimental/autographics-auto-driver/sdk/frozen`（681 文件）并写入 `sdk/RETIRED.md`，清理磁盘未跟踪 `.sdk-source/`（关闭 `K-02` / `C-08` / `UK-06`） |

## 2. 中立保留边界与静态守卫（SD-DETAIL / B-10 / S-25 / F-15）

1. **中立保留（不因目录名盲删）**：`a2r-std`、`auto-atom`、`auto-val`、`auto-text-core`、`auto-media-core`、`auto-terminal-core`、`auto-bindgen`、`auto-lang-core::vm::host_capabilities`、`auto-lang-core::vm::ffi::http_server::serve_blocking_stdnet`、`auto-lang-core::vm::ffi::stdlib::shim_storage_*` 与 `auto-lang-core::trans::{SourceMapEntry, emit::source_line_for_output, rust::RustTrans::code_region_mask}` 均作为真实中立或宿主兼容接口保留。
2. **ACE 工作区零旧链可达（`B-10` / `V-01` / `V-02`）**：`retirement_gate_987.rs` 验证 `experimental/ace/crates/*/src` 对 `auto_lang_core::vm`、`auto_lang_core::trans`、`trans::escape`、`AutoInterpreter`、`execution_engine` 与 `MUSK_BACKEND=vm` 保持零引用，且负控对合成注入精确报红。
3. **A2C 替代旧 C 装配（`S-25` / `V-09` / `V-NATIVE`）**：`p987_a2c_replaces_legacy_c_stdio_assembly` 验证通过 `ace-m2-build` `TargetKind::A2c` 打包并校验 C 目标 SDK，不经过旧 `CTrans`。
4. **账目修正（`F-15` / `K-03` / `D-984-10` A04）**：
   - `F-15`：`auto-forge-legacy/backend/Cargo.toml` 仅依赖中立基础 crate `auto-atom` / `auto-val`，零旧引擎依赖；
   - `K-03`：`auto-os/apps/auto-notes/vendor/` 仅含 `auto-down` 子模块与 `stylekit`/`themes` 包，无旧引擎 vendored 副本（`jade-garden/back/server/Cargo.toml` 仅在其独立服务器包内引用 `auto-lang`）；
   - `D-984-10` A04：`auto-os/apps/auto-term/Cargo.toml` workspace 零退役 crate 路径钉。
5. **机器级 Junction 清理（`K-06`）**：已移除 `C:/Users/zhaop/.auto/libs/stdlib` Junction（保留源仓库 `D:/autostack/auto-lang/stdlib/ace` 完整）。

## 3. 无旧链冻结重建与仓外重验（SD-CFG-HANDOFF / SD-TARGET-SCOPE / SD-B-PARITY）

- **同源 AC 运行时（`runtime-dev`）**：
  - `ac_text_runtime.lib`（`1.20s`）：SHA-256 `F1A0AC9A9A771FC74B46EA19693698E2F2904B295C5AD02A04BA39083D8C1EC7`
  - `ace_collections_runtime.lib`：SHA-256 `C49B045578ECAC7A0EF5702D53827936EDC5C1F376EA73F694C15A02350C8137`
- **仓外 E2E（`run_p987_e2e.py`，不设 `AUTO_ACE_CANDIDATE=1`）**：
  - `man-install v1`（`35.313s`）→ 重定位后默认 `auto.exe` 执行 `B01.at -> 14`（`2.49s`）；
  - `cfg-probe` 合法 `pac.at`（`same_sdk: true`, `config.engine: "av"`, `legacy_dispatch: 0`, `1.629s`）、畸形 `pac.at` `ace.config/invalid`（`0.136s`）、恢复 `-> 14`（`1.061s`）；
  - 默认 `auto.exe` 对 `trans --path ... gd` 具名拒绝 `ace.target/deferred`（`0.078s`）；
  - 升级 v1→v2（`68.131s`，外部用户数据 SHA-256 逐字节一致）→ 显式 `rollback` v2→v1 并执行 `B01.at -> 14`（`16.731s`）；
  - `ac-build`（`System32`-only PATH，删除 `build-v1`）：`verify`（`0.006s`）、`run --target av -> 14`（`0.045s`）、`run --target native -> 14`（`0.08s`）、升级 `-> 17`、回滚 `-> 14`。
- **MIX-07 与固定门**：`ace-abi` `f0_t16_mix07` **2/2 PASS**（`6.08s`）；`retirement_gate_987` **5/5 PASS**（`3.40s`）；`obligation_ledger` **8/8 PASS**。

## 4. 义务账本收口（`159 / 162`）与边界声明（SD-LINUX-PHASE）

- 本规范关闭 PLAN-987 全部 7 项可执行分母义务：**`S-25`、`A-11`、`B-10`、`C-08`、`F-15`、`K-02`、`K-03`**。
- 162 行义务账本（`ab-obligations.tsv`）最终收敛为 **`159 landed / 3 pending / 0 inflight`**（仅余 3 项经用户裁定延期至 v0.7/M3 的目标：`B-04`、`B-06`、`C-05`）。
- **Linux 标准库验证（`SD-LINUX-PHASE`）**：按 2026-11-14 用户裁定，Windows 环境不运行 Linux/WSL 用例，维持 `deferred-required / NOT_RUN (owner=PLAN-1063)`。
- **M2 终验结论（`REP-01..11` / `V06-ACE-01..05`）**：在 Windows 生产范围（AV / AC / A2R 三端能力齐平、A2C/A2PY 覆盖、Vue Web 与 Iced 桌面、AutoMan/AutoWeb/AutoShell/AutoMusk/AutoOS 消费闭包、隔离安装与无旧链重建）达成 M2 最终签章。

## 5. PLAN-1275 Windows UI / Vue / 后端旧入口退役增量（`SD-RETIRE`，2026-12-07）

- **落地提交**：`auto-ui master @ c5f66863`、`auto-man master @ 5ad481d6`、`auto-os main @ 4abef0ad`。
- **新增退役入口与负控守卫**：
  - `AUTO_UI_ACE_VUE=0|false|no|legacy|vm` → `ace.vue/legacy-retired`（`auto-man/main.rs`、`auto-ui-tools/vue.rs`）；
  - `AUTO_ACE_CANDIDATE=0|false|no|legacy|vm` → `ace.engine/legacy-retired`（`auto-man/main.rs`、`cmd_watch.rs`）；
  - `auto run -r vm` / `render: "vm"` / `auto_ui_runtime::run_file_dynamic_ui` → `ace.ui/vm-retired`（`auto-man/main.rs`、`cmd_run.rs`、`auto-ui-tools/run_vm.rs`、`auto_ui_tool.rs`）；
  - `auto-ui-tool --internal-vm-http-server` → `ace.ui/vm-http-retired`（`auto_ui_tool.rs`）；
  - `AUTO_BACKEND_IMPL=vm` / split-mode VM HTTP / `desktop_backends` `managed_process()` 与 `profile == "vm"` → `ace.backend/vm-retired`（`run_vue.rs`、`run_vm.rs`、`desktop_backends.rs`）。
- **验证收据**：`plan1275_windows_ui_retirement` 2/2 PASS、`plan982_vue_ui_cli` (`p1275_windows_vue_retired_knobs_refused`) PASS、`plan005_av_ui_cli -- --test-threads=1` 11/11 PASS、`test_vue_desktop_track.py` 4/4 PASS。
- **保留与后继边界（`PLAN-1277`）**：`auto-ui-runtime`（含 `back_proxy` split AV 通道）、`auto-lang-core/src/{vm,trans,interpreter}` 与 `test_cases/` 在本计划内按 r4 用户裁定保留，等待在途 worktree（`1252` / `1143` / `1273` / `1279`）合入后由 [PLAN-1277](../../plans/1277-ace-age-experimental-promotion.md) 完成整库退役替换与 `experimental/` 扶正。
