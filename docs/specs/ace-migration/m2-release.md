# ACE M2-B 发行打包与默认切换规范（PLAN-986 FINAL）

- **状态**：landed（PLAN-986 FINAL，2026-12-07）
- **前置基线**：[PLAN-985](../../plans/archive/985-ace-m2-certification.md)（`m2-certification.md`，143 landed / 19 pending / 0 inflight）
- **后续移交**：[PLAN-987](../../plans/987-ace-m2-retirement.md)（旧 AutoVM/A2X 退役、无旧链重编、M2 最终签章）

## 1. 发行波次与多仓提交清单（SD-RELEASE-WAVES / SD-PHASE）

PLAN-986 FINAL 在六仓（`auto-lang` / `auto-man` / `auto-web` / `auto-musk` / `auto-shell` / `auto-os`）完成 M2-B 隔离安装、升级/回滚事务、默认引擎切换与同源运行时装配：

| 仓库 | 分支 / 基线 | 关键交付与职责 |
|---|---|---|
| `auto-lang` | `plan-986-dev`（基于 `master@5fd42864fa`） | `regen.sh` 修复（`0d1424ea2c`）；同源 AC 运行时库；`ac-build` + `ace-abi` 验证；本规范、`replacement-scope-and-evidence.md`、`assembly-manifest.md` 与 `ab-obligations.tsv`（152/162） |
| `auto-man` | `plan-986-dev`（基于 `3d9d879db2`） | `man-install.py`（`--candidate-dir` / `--ac-runtime-dir` / `rollback` / `supported_targets` / `deferred_targets`）+ `test_install_transaction.py` 12/12（`aac1f3c`）；`ace_candidate.rs` stdin 修复 + `cmd_trans.rs` `ace.target/deferred` 拒绝（`72f2f0d`） |
| `auto-web` | `plan-986-dev`（基于 `5d974063ba`） | `Cargo.lock` 离线同步 + `man-install.py` vendor 同步（`7b9d609`）；`web-install.py` 泛化至 `experimental/ace/*` + `stdlib/ace` + `experimental/ace/grammars`（`243b9b1`） |
| `auto-musk` | `plan-986-dev`（基于 `df232caeb2`） | `install.sh` 钉住兄弟仓修订、`install-manifest/1` 暂存与备份交换、移除 `reset --hard`（`aeaabe6`） |
| `auto-shell` | `plan-986-dev`（基于 `ef727c6d73`） | `ash` / `ash-server` 默认 Windows AV 切换与 `run_vm.ps1` 修复（`9c3bee9` / `5616363` / `7893b93`） |
| `auto-os` | `plan-986-dev` | `scripts/tests/test_v_shell_age.py` 接入 `desktop.at` `ac` 车道（`8ca18ce`，`D-984-09`） |

## 2. 候选产物与同源 AC 运行时（SD-01 / SD-DETAIL）

1. **985 认证基线候选**：`D:/autostack/plan-artifacts/plan-985/formal-candidate-264674389f/candidate/`（`auto-ui-tool.exe` `5BD26F71E190A2818720C9A81D160B934E02C0149D9995937C4431064289184F`、`ui-desktop.exe` `48F9A701A04C1E0E993DDACBCC019A889F823F649C1556BDFE93049F34826EC2`、`auto.exe` `964A678497677F26D542F6D6B559AB80650CFFC070F1ED9A6E72C33E184743E7`）。
2. **986 候选 `auto.exe`**：以 `--locked --offline -p auto --bin auto --features ace-candidate` 从修复后的 `auto-man@72f2f0d` 编译（SHA-256 `a336a9b0244df849bf0a910b8e504b9c10c75a85af77425f93e89b99d66c70a9`），修复非 `str` 参数 `main()` 在管道 stdin 挂起的问题，并对 `gd`/`tscn`/`godot` 目标输出具名拒绝 `ace.target/deferred`。
3. **同源 AC 运行时库**（在 `lang-986/auto-lang` 同源编译并冻结供 `man-install.py --ac-runtime-dir` 打包）：
   - `ac_text_runtime.lib`（1.45s）：SHA-256 `A2E9255868A4770BB9AAB62D6C0D3DB81DE78CEAF58BAB729D588BDFCE052AE9`
   - `ace_collections_runtime.lib`（2.94s）：SHA-256 `41105CDF881B126584348646CAC614B1FA9AB7A3A91CF8B5B1B589684A8C3D5C`

## 3. 配置交接与目标范围裁定（SD-CFG-HANDOFF / SD-TARGET-SCOPE）

- **SD-CFG-HANDOFF（`AC-CFG-HANDOFF`）**：隔离安装产物对含 `pac.at` + `main.at` 的工程在开放管道 stdin 下执行退出码 0（`0.212s`），输出 `14`、`same_sdk: true`、`config.engine: "av"`、`legacy_dispatch: 0`、`execution.engine: "av"`；畸形 `pac.at` 返回退出码 1（`ace.config/invalid`）且零状态写入；恢复 `pac.at` 后退出码 0 返回 `14`。
- **SD-TARGET-SCOPE（`AC-TARGET-SCOPE`）**：
  - `godot` / `gd` / `tscn` 在 `AUTO_ACE_CANDIDATE=1` 下具名拒绝（退出码 1，`ace.target/deferred`），与 Jet/Ark 一并按用户裁定延期至 v0.7。
  - Vue/TS 生产生成轨道在 `AUTO_UI_ACE_VUE=1` 下对 `001-helloworld` 退出码 0，于 `vue-probe/gen/front/vue` 产出 26 个文件。

## 4. 隔离安装、升级/回滚与无开发树运行（SD-NATIVE / SD-DETAIL）

1. **`man-install.py` 事务验证（`T-08`）**：
   - `test_install_transaction.py`：**12/12 PASS**（`0.36s`，最大单测 `0.08s <= 10.000s`）。
   - `run_t08_e2e.py`：**11/11 PASS**：v1 安装（`50.874s`）、目录重定位（`9.237s`）、剥离 PATH 运行 `B01.at -> 14`、`prepare`/`verify`/`swap` 失败注入全部拒绝且保留 v1、篡改候选拒绝、v1→v2 平滑升级（`53.553s`）且用户数据 SHA-256 逐字节一致、显式 `rollback` v2→v1 并运行 `B01.at -> 14`（`19.907s`）、再次升级 v2（`53.217s`）。
2. **`ac-build` SDK 打包与双路径运行（`T-08` / `T-09` Path 1 & 2）**：
   - `run_ac_build_e2e.py`：**7/7 PASS**：`ac-build install --target av,native`（`3.086s`）→ 删除 `build-v1` → 仅保留 `C:\Windows\System32;C:\Windows` 的 PATH 下 `verify`（`0.013s`）、`run --target av -> 14`（`0.061s`）、`run --target native -> 14`（`0.079s`）；`install-manifest.json` 严格分离 `build_inputs` 与 `run_dependencies` 且无本机开发路径；升级 v2 `native -> 17`（`3.071s`）；显式 `rollback` v1 `native -> 14`（`0.009s`）。
   - `ace-m2-build` SDK 测试：`sdk_identity` **5/5 PASS**（`3.19s`）、`sdk_install` **8/8 PASS**（`0.53s`）、`sdk_pack` **10/10 PASS**（`3.96s`）。
   - `ace-abi` `f0_t16_mix07`：**2/2 PASS**（`5.42s`）。
3. **Web / Musk 安装器（`K-04` / `K-05` / `F-12`）**：
   - `web-install.py`：`source`（39 包）→ `verify-source` → `install` → `verify` → `--fail-point swap`（退出码 2 且保留原安装）→ 恢复后 `verify`（退出码 0，4198 文件）。
   - `auto-musk/install.sh`：Git Bash `bash -n` 与 `install.sh --dry-run` 通过；使用钉住修订、`install-manifest/1` 暂存与备份交换，无 `reset --hard`。

## 5. 双引擎默认切换与跨仓门禁（SD-B-PARITY / D-984-09 / D-984-03）

- **D-984-09（`F-01` OS Desktop）**：`auto-os/scripts/tests/test_v_shell_age.py --strict-shell` **22/22 PASS**（`shell.at`、`desktop.at`、`switcher.at`、`notification_center.at`、`dashboard.at` 全部 5 个桌面模块在 `ac` 车道通过 + Node 根三车道齐平）；缺少 `ACE_TEXT_RUNTIME_LIB` 负控退出码 1（`VM_SESSION_FATAL: ace.desktop.ac-module: build failed`）。
- **D-984-03（`auto-shell` 默认 Windows AV）**：`ace_repl` **7/7**（`30.39s`）、`ace_script` **27/27**（`5.36s`）、`examples_parity` **4/4**（`0.24s`）、`examples_smoke` **1/1**（`7.67s`）、`ash-server --test script_engine_selection` **7/7**（`0.37s`）；隔离 `ash.exe` 默认 Windows AV `-c` / `<script>` / `--script-engine av` 均退出 0 输出 `14` 且 `ASH_ENGINE_TRACE` 报告 `engine=av`。
- **`auto-lsp` 路径核查记录**：`auto-lsp` 实际位于 `D:/autostack/auto-ui/crates/auto-lsp`（非 `auto-lang` 仓内），`auto-vscode/build-lsp.ps1` 仍指向 `auto-lang`，作为构建脚本定位发现记录在案，不阻断 M2-B 发行（已在 PLAN-971 完成 ACE 诊断接线）。

## 6. 分母义务关闭（`ab-obligations.tsv`：152 / 162）与边界移交（SD-LINUX-PHASE）

本规范落地并锚定 PLAN-986 全部 9 项分母义务：
- `F-01`（OS host/desktop）
- `C-11`（auto-ui 安装）
- `F-12`（安装脚本）
- `K-01`（`man-install.py`）
- `K-04`（`web-install.py`）
- `K-05`（`musk install.sh`）
- `K-06`（`C:/Users/zhaop/.auto` 现存安装：已只读盘点含旧 `auto-man_0.0.14.exe`/`libs`/`cache`/`sandbox`/`auto-up.at`，保留至 PLAN-987 统一清理）
- `K-07`（本机引擎二进制）
- `K-08`（启动/脚本硬编码：`regen.sh` 等）

**移交边界**：
- **Linux 标准库验证（`SD-LINUX-PHASE`）**：按 2026-11-14 用户裁定，Windows 环境不运行 Linux/WSL 用例，记为 `deferred-required / NOT_RUN (owner=PLAN-1063)`。
- **M2 最终签章与旧链退役（`PLAN-987`）**：剩余 7 项可执行分母义务（`S-25`、`A-11`、`B-10`、`C-08`、`F-15`、`K-02`、`K-03`）及 `C:/Users/zhaop/.auto` 实机清理、`D-984-10`（`auto-vm` 与旧执行器退役）全部移交 `PLAN-987`；3 项用户延期项（`B-04`、`B-06`、`C-05`）保持 `pending` 至 v0.7。

## 7. PLAN-1274 / PLAN-1275 Windows 候选与默认 UI/CLI/服务切换增量（`SD-RELEASE`）

- **PLAN-1274 落地基线**（2026-12-07，已归档）：`auto-man@659ac25`、`auto-shell@e5aea62`、`auto-web@9f2f1d4`、`auto-lang@bbce37e9fd`。默认 `auto.exe` 在 Windows 全面切换至 ACE CLI/配置/Rust 转译/Web A2R 与 `ash` AV 默认入口，并对 `AUTO_ACE_CANDIDATE=0|legacy` 与旧 VM 服务入口具名拒绝。
- **PLAN-1275 落地基线**（2026-12-07，已归档）：`auto-ui@c5f66863`、`auto-man@5ad481d6`、`auto-os@4abef0ad`、`auto-lang`（本规范提交）。
  - 同一 Windows 候选二进制对（`auto.exe` + `auto-ui-tool.exe`）在无任何用户环境变量开关下驱动 `desktop.ps1 -Track vue`（`AUTO_UI_ACE_VUE=1`）与 Iced A2R（`AUTO_UI_ENGINE=a2r`），`test_vue_desktop_track.py` **4/4 PASS**（`64.638s`）。
  - `auto-man` `plan005_av_ui_cli` 11/11、`plan982_default_switch_cli` 5/5、`plan982_iced_ui_cli` 4/4、`plan982_vue_ui_cli` 4/4、`plan982_ace_watch_fastpath` 1/1 全部在同源候选上通过。
- **整库物理删码与 `experimental/` 扶正边界**：按 2026-12-07 r4 用户裁定，在途 worktree（`1252` / `1143` / `1273` / `1279`）合并前保留 `auto-lang-core/src/{vm,trans,interpreter}`、`test_cases/` 与 `auto-ui-runtime`，整库退役替换与 `experimental/` 扶正统一由 [PLAN-1277](../../plans/1277-ace-age-experimental-promotion.md) 执行。
