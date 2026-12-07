# PLAN-987 交付报告（M2-B 旧链退役与 M2 最终签章）

- **计划**：[987-ace-m2-retirement.md](../archive/987-ace-m2-retirement.md)
- **完成日期**：2026-12-07
- **总体结论**：PLAN-987 全部退役、无旧链冻结重建、跨仓 E2E、独立复审（`approved`）与四仓落主已完成；162 行义务账本收敛至 **`159 landed / 3 pending / 0 inflight`**，在 Windows 生产范围达成 **M2 最终签章**。

## 1. 四仓落主提交（`--ff-only`）

| 仓库 | 分支 | 落主提交 SHA | 说明 |
|---|---|---|---|
| `auto-lang` | `master` | `e963353073` | 退役 `crates/auto-vm` 与 `auto-vm` 组、`retirement_gate_987.rs`、`m2-retirement.md`、`SD-02`/`SD-03`/`SD-04`、`ab-obligations.tsv`（159/162） |
| `auto-man` | `master` | `a517f04` | `ace-candidate` 纳入 `default`、移除 `AutoInterpreter`（`A-11`）、默认 `template_engine`/`cmd_trans` 切换 |
| `auto-musk` | `main` | `d6b0abd` | 退役 `vm_backend.rs`、`MUSK_BACKEND=vm` 具名拒绝 `musk.backend/vm-retired`、`backend/Cargo.lock` 同步 |
| `auto-ui` | `master` | `a0d743d7` | 退役 681 文件 `sdk/frozen` 并添加 `RETIRED.md`（`K-02`/`C-08`/`UK-06`），清理磁盘 `.sdk-source/` |

## 2. 无旧链重建产物哈希

- **默认特性 `auto.exe`**（`auto-man@a517f04`，无 `--features ace-candidate`）：SHA-256 `D27C3D290EB62E1D9FE57D50A7DB8A17A8E37BF8C94793A46E0E146D294EA9D8`
- **同源 `ac_text_runtime.lib`**（`runtime-dev`，`1.20s`）：SHA-256 `F1A0AC9A9A771FC74B46EA19693698E2F2904B295C5AD02A04BA39083D8C1EC7`
- **同源 `ace_collections_runtime.lib`**（`runtime-dev`）：SHA-256 `C49B045578ECAC7A0EF5702D53827936EDC5C1F376EA73F694C15A02350C8137`

## 3. 核心验证结果与耗时摘要

- `retirement_gate_987.rs`：5/5 PASS（`3.40s`；单测 `0.017s`–`9.975s` `<= 10.000s`）
- `auto-man-runtime --lib` + `plan982_ace_config_b`（2/2，`0.66s`）+ `plan982_ace_template_tx`（3/3，`0.01s`）+ `cargo check -p auto --all-features` PASS
- `run_p987_e2e.py`（不设 `AUTO_ACE_CANDIDATE=1`）：
  - `man-install v1`（`35.313s`）→ 重定位 `B01.at -> 14`（`2.49s`）
  - `cfg-probe` 合法 `pac.at`（`1.629s`）、畸形 `pac.at` `ace.config/invalid`（`0.136s`）、恢复 `-> 14`（`1.061s`）
  - `trans --path ... gd` 具名拒绝 `ace.target/deferred`（`0.078s`）
  - 升级 v1→v2（`68.131s`，用户数据一致）→ `rollback` v2→v1 并 `B01.at -> 14`（`16.731s`）
  - `ac-build` `System32`-only：`verify`（`0.006s`）、`run av -> 14`（`0.045s`）、`run native -> 14`（`0.08s`）、升级 `-> 17`、回滚 `-> 14`
- `ace-abi` `f0_t16_mix07`：2/2 PASS（`6.08s`）
- `auto-lang` 固定组（`run-y2vsnqh1`）：`infra-fixed`（113）/ `ace-m2-build`（69）/ `generated-delivery-controls`（15）/ `integration`（3433）全 PASS
- `auto-lang-core --lib obligation_ledger`（`master` 复验）：8/8 PASS（`0.14s`）

## 4. 具名边界（维持显式）

- **Linux 标准库验证**：`deferred-required / NOT_RUN (owner=PLAN-1063)`
- **Godot / Jet / Ark**：延期至 v0.7/M3（`ab-obligations.tsv` 仅余 `B-04`/`B-06`/`C-05` `pending`）

## 5. T-07 清理收据（2026-12-07）

- **Worktree 守卫与移除**：`D:/autostack/.wt/lang-987/` 下全部 9 个 worktree（`auto-ai`、`auto-down`、`auto-lang`、`auto-man`、`auto-musk`、`auto-os`、`auto-shell`、`auto-ui`、`auto-web`）均经 `wt-guard.ps1` 检验输出 `clean`，随后全数移除并删除已合入的 4 个 `plan-987-dev` 分支及空组目录 `.wt/lang-987/`。
- **暂存与本机清理**：已删除 `D:/autostack/plan-artifacts/plan-987/` 并刷新 `D:/autostack/plan-artifacts/.retention/policy.json`；已移除本机 `C:/Users/zhaop/.auto/libs/stdlib` Junction（保留源仓库 `D:/autostack/auto-lang/stdlib/ace`）与 `auto-ui` 未跟踪 `.sdk-source/`。
