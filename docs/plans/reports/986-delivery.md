# PLAN-986 交付报告

- **计划**：[986-ace-m2-release.md](../archive/986-ace-m2-release.md)
- **完成日期**：2026-12-07
- **总体结论**：PLAN-986 FINAL 全部目标、跨仓交付、独立复审（`approved`）与合入验证已完成；162 行义务账本推进至 **`152 landed / 10 pending / 0 inflight`**。

## 1. 六仓落主提交（`--ff-only`）

| 仓库 | 分支 | 落主提交 SHA | 说明 |
|---|---|---|---|
| `auto-lang` | `master` | `8f87f9fd6c` | `regen.sh`、`m2-release.md`、`replacement-scope-and-evidence.md`、`assembly-manifest.md`、`ab-obligations.tsv`（152/162） |
| `auto-man` | `master` | `72f2f0d` | `man-install.py`、`test_install_transaction.py`（12/12）、`ace_candidate.rs` stdin 修复、`cmd_trans.rs` deferred target 拒绝 |
| `auto-web` | `master` | `243b9b1` | `Cargo.lock` 同步、`vendor/man-install.py` 同步、`web-install.py` |
| `auto-musk` | `main` | `aeaabe6` | `install.sh` 钉住修订与事务暂存/回滚 |
| `auto-shell` | `main` | `7893b93` | `ash` / `ash-server` 默认 Windows AV 与 `run_vm.ps1` |
| `auto-os` | `main` | `7ab9d08` | `test_v_shell_age.py` `desktop.at` `ac` 车道（`D-984-09`） |

## 2. 候选产物与同源 AC 运行时哈希

- **986 `auto.exe`**（`auto-man@72f2f0d`，`--features ace-candidate`）：SHA-256 `a336a9b0244df849bf0a910b8e504b9c10c75a85af77425f93e89b99d66c70a9`
- **`ac_text_runtime.lib`**（`1.45s`）：SHA-256 `A2E9255868A4770BB9AAB62D6C0D3DB81DE78CEAF58BAB729D588BDFCE052AE9`
- **`ace_collections_runtime.lib`**（`2.94s`）：SHA-256 `41105CDF881B126584348646CAC614B1FA9AB7A3A91CF8B5B1B589684A8C3D5C`

## 3. 核心验证结果与耗时摘要

- `test_install_transaction.py`：12/12 PASS（`0.36s`，max `0.08s`）
- `run_t08_e2e.py`（`man-install.py` 隔离安装/重定位/故障注入/升级/回滚）：11/11 PASS
- `run_ac_build_e2e.py`（`ac-build` `System32`-only PATH、删除 `build-v1`、`av/native -> 14`、升级 `-> 17`、回滚 `-> 14`）：7/7 PASS
- `run_step43.py`（`AC-CFG-HANDOFF` & `AC-TARGET-SCOPE`）：`cfg-probe` `0.212s`、`same_sdk: true`、`config.engine: "av"`、`legacy_dispatch: 0`；畸形 `pac.at` `ace.config/invalid`；`godot` `ace.target/deferred`；Vue/TS `001-helloworld` 26 文件
- `auto-os/scripts/tests/test_v_shell_age.py --strict-shell`（`D-984-09`）：22/22 PASS（5/5 桌面模块 `ac` 车道 + Node 3 车道）
- `auto-shell`（`D-984-03`）：`ace_repl` 7/7（`30.39s`）、`ace_script` 27/27（`5.36s`）、`examples_parity` 4/4（`0.24s`）、`examples_smoke` 1/1（`7.67s`）、`script_engine_selection` 7/7（`0.37s`）
- `ace-abi` `f0_t16_mix07`：2/2 PASS（`5.42s`）
- `ace-m2-build` SDK 测试：`sdk_identity` 5/5（`3.19s`）、`sdk_install` 8/8（`0.53s`）、`sdk_pack` 10/10（`3.96s`）
- `auto-lang` 固定组（`run-n0zj2o7t`）：`ace-m2-build` / `ace-artifacts` / `generated-delivery-controls` / `integration` 全 PASS
- `auto-lang-core --lib obligation_ledger`（`master` 复验）：8/8 PASS（`0.12s`）

## 4. 具名边界与移交 PLAN-987

- **Linux 标准库验证**：`deferred-required / NOT_RUN (owner=PLAN-1063)`
- **Godot / Jet / Ark**：延期至 v0.7（`ace.target/deferred` 具名拒绝）
- **`auto-lsp` 路径定位记录**：`auto-lsp` 位于 `D:/autostack/auto-ui/crates/auto-lsp`，`auto-vscode/build-lsp.ps1` 仍指向 `auto-lang`
- **移交 `PLAN-987`**：`S-25`、`A-11`、`B-10`、`C-08`、`F-15`、`K-02`、`K-03`、`C:/Users/zhaop/.auto` 实机清理、`auto-vm`/旧执行器退役与 M2 最终签章

## 5. T-07 清理收据（2026-12-07）

- **Worktree 守卫与移除**：`D:/autostack/.wt/lang-986/` 下全部 9 个 worktree（`auto-ai`、`auto-down`、`auto-lang`、`auto-man`、`auto-musk`、`auto-os`、`auto-shell`、`auto-ui`、`auto-web`）均经 `wt-guard.ps1` 检验输出 `clean`，随后全数移除并删除已合入的 6 个 `plan-986-dev` 分支及空组目录 `.wt/lang-986/`。
- **暂存清理**：已删除 `D:/autostack/plan-artifacts/plan-986/` 并刷新 `D:/autostack/plan-artifacts/.retention/policy.json`；`D:/autostack/plan-artifacts/plan-985/formal-candidate-264674389f/candidate/` 已核对完整保留供 `PLAN-987` 消费。
