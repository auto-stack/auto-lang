# PLAN-985 交付报告

`PLAN-985`（M2 两阶段验收与完整义务联合认证）已完成 M2-B 六仓同版候选验收、T-05 独立终审（`pass`）、规范沉淀与 `master` 落主，并正式向 `PLAN-986 FINAL` 签发候选交接收据。

## 1. 交付与候选身份

- **AutoLang 交付基线**：`master` `--ff-only` 交付提交 `3319bf5b57d97153c07e5d3534fb45d6441b6897`（变基等价实现提交 `b2805875ebe1e298fe68727d9626145dc6913208`，原独立复审基线 `264674389fc0ae0aa822826b7ec5d02395c17866`，`git range-diff` 28/28 全 `=`）。
- **六仓候选提交**：`auto-lang@b2805875eb`、`auto-ui@deb0d92164`、`auto-man@3d9d879db2`、`auto-web@5d974063ba`、`auto-down@5b2dd60ef5`、`auto-os@e201e5a4a0`（全部 `--locked --offline`）。
- **盖章产物清单**（`D:/autostack/plan-artifacts/plan-985/formal-candidate-264674389f/candidate/`，`ace-candidate.json` `format: 1`，具名保留至 `PLAN-986 FINAL` 完成）：
  - `auto-ui-tool.exe`：blake3 `7fc7954b7bc070b6340818f787f54f9c72ce486aad1611214a76a561805c5882`，SHA-256 `5BD26F71E190A2818720C9A81D160B934E02C0149D9995937C4431064289184F`
  - `ui-desktop.exe`：blake3 `a5dbb44a8fbd52dee82e96eb8ba66710fd779886919d410d9e3dbd79c5b4495f`，SHA-256 `48F9A701A04C1E0E993DDACBCC019A889F823F649C1556BDFE93049F34826EC2`
  - `auto.exe`：blake3 `37ea60a3c95625f9085b34136e4d8faa2a6e98eca7db2b625d846cd55f7d519a`，SHA-256 `964A678497677F26D542F6D6B559AB80650CFFC070F1ED9A6E72C33E184743E7`

## 2. 正式验证汇总

| 验证项 | 结果 | 备注 / 耗时 |
| --- | --- | --- |
| `auto-lang-core` | **1695 PASS**（11 excluded） | `38.32s`；含 `obligation_ledger` 8/8、`aac_baseline` 8/8、`value_json` 3/3、`plan814` 3/3 |
| `auto-lang` | **1777 PASS**（871 excluded） | `191.61s` |
| `auto-generation-core` | **51/51 PASS** | `41.97s` |
| `infra-fixed` / `corpus` / `ace-batch` / `ace-source` | **113 / 240 / 12 / 1325 PASS** | 联合 `125.25s` |
| `ace-facade` / `ace-runtime` / `ace-native` | **226 / 84 / 530 PASS** | `54.68s` + `94.33s` |
| `ace-host-suites` / `ace-rust-lowering` / `ace-toolchain` | **25 / 4 / 97 PASS** | `50.58s` / `3.90s` / PASS |
| `ace-abi` / `ace-adapters` | **397 / 122 PASS** | `ace-abi` 0 残留子进程 |
| `ace-av` | **2256 PASS + 4 `-j 1` PASS** | `1414.13s` 联合 + `74.36s` 串行重放 |
| `ace-native-worker` / `auto-test-case`（`SF-1`） | **43/43 + 169/169 PASS** | `10.75s` + `2.15s`（联合 `14.92s`） |
| OS-064 四道门（`V-SHELL-AGE` / `V-NEG` / `host_proof_mix` / `submodules`） | **21/21 / 5/5 / 4/4 / 28/28 healthy** | `host_proof_mix` 显式回显候选目录重验 `68.934s` |

## 3. 义务账本、债务闭环与下游交接

- **义务账本**：`ab-obligations.tsv` 维持 162 行 = **`143 landed / 19 pending / 0 inflight`**（3 行用户裁定延期至 v0.7：`B-04`/`B-06`/`C-05`；9 行交 `PLAN-986 FINAL`；7 行交 `PLAN-987`）。
- **本批已闭环债务**：`D-1148-02`、`D-1108-03`、`D-1190-05`、`D-1097-19`、`D-1216-04`、`D-1216-05`、`D-1157-01`；`D-984-09`（桌面 AC 同源 `ac_text_runtime.lib`）与 `D-984-10` 分别随候选交 `PLAN-986 FINAL` 与 `PLAN-987`。
- **批量回归里程碑注记**：`PLAN-985` 为命名里程碑交付（M2-B 认证与候选交接），按 `AGENTS.md` 在主检出后续单实例批量回归日程中触发 `cargo t all`（当前基线收据 `docs/plans/.last-batch-regression.json` 覆盖至 `PLAN-1180`）。

[归档计划](../archive/985-ace-m2-certification.md) · [独立复审](985-independent-review.md) · [M2 认证规范](../../specs/ace-migration/m2-certification.md) · [M2 阶段验证规范](../../specs/auto-test-case/ace-m2-stage-verification.md)
