# PLAN-986 独立复审报告（T-05）

- **复审日期**：2026-12-07
- **复审结论**：**`approved`**
- **复审角色**：Independent PLAN-986 Final Reviewer（只读核验）

## 1. 冻结 Worktree 提交基线（全数 `dirty=0`）

| 仓库 | 冻结 SHA（复审时点） | 合入 `master`/`main` 后 SHA |
|---|---|---|
| `auto-lang` | `15d66389e3a6c56340cf4847afddef242d5c2b03` | `4b207e46d9`（含 `8f87f9fd6c` 重钉 `m2-autoui.md`） |
| `auto-man` | `72f2f0d036481c82f33eb8ef3c28601793763788` | `72f2f0d` |
| `auto-web` | `243b9b149d751ffcdd4aef9f673700831f6ed9c5` | `243b9b1` |
| `auto-musk` | `aeaabe66bfcb821733bc809d4f1f8ac7cb4d9d37` | `aeaabe6` |
| `auto-shell` | `7893b9397dc993460858897787a5594c98a164da` | `7893b93` |
| `auto-os` | `8ca18ce530d3e2b61da9dfd561e03233c01ba9db` | `7ab9d08` |

## 2. 逐项核验结论

1. **跨仓实现差异（`T-01..T-09`、`AC-*`、`V-*`、`SD-*`）**：
   - `auto-lang`：`regen.sh` 解析 `PATH` 或 `auto-man/target/debug/auto.exe`；规范与账本沉淀完整。
   - `auto-man`：`man-install.py` 支持 `--candidate-dir`、`--ac-runtime-dir`、`ace-candidate.json` 校验与 `rollback`；`test_install_transaction.py` 新增 12/12 用例（最大单测 `0.08s <= 10.000s`）；`ace_candidate.rs` 修复非单 `str` 参 `main()` 管道 stdin 阻塞；`cmd_trans.rs` 在 `ace-candidate` 下对 `gd`/`tscn`/`godot` 返回具名拒绝 `ace.target/deferred`。
   - `auto-web`：`web-install.py` 扩展至 `stdlib/ace` 与 `experimental/ace/grammars`，同步 `vendor/man-install.py` 与 `Cargo.lock`。
   - `auto-musk`：`install.sh` 钉住兄弟仓修订（移除 `reset --hard`），使用 `--locked`、`musk-install/1` 暂存与备份保留。
   - `auto-shell`：`run_vm.ps1` 修复路径解析；`ash` / `ash-server` 默认 Windows AV 切换（`D-984-03`）。
   - `auto-os`：`test_v_shell_age.py` 接入 `desktop.at` `ac` 车道（`D-984-09` 5/5 桌面模块全绿）。
2. **规范与义务账本**：
   - `docs/specs/ace-migration/m2-release.md` 为 LF 行尾，`sha256[:16] = 25e1fd2d2b645401`。
   - `ab-obligations.tsv` 为 LF 行尾，162 行共 `152 landed / 10 pending / 0 inflight`；PLAN-986 全部 9 项（`C-11`、`F-01`、`F-12`、`K-01`、`K-04..K-08`）均已 `landed` 并锚定至 `m2-release.md:25e1fd2d2b645401`；其余 10 项 `pending` 为 3 项用户延期（`B-04`、`B-06`、`C-05`）及 7 项移交 PLAN-987 项（`S-25`、`A-11`、`B-10`、`C-08`、`F-15`、`K-02`、`K-03`）。
   - Linux 标准库验证诚实标记为 `deferred-required / NOT_RUN (owner=PLAN-1063)`，无伪造通过或未授权延期。
3. **测试与实机证据**：
   - `run-n0zj2o7t/results.json`：4 个固定组全绿（`ace-m2-build` 64/64、`ace-artifacts` 43/43 + 1 excluded、`generated-delivery-controls` 15/15、`integration` 3433/3433 + 882 excluded），14 个 `p986_*` 单测均在 `0.374s`–`8.997s`（`<= 10.000s`）。
   - `v-shell-age-ac.json` 22/22 `ok: true`；`cfg-probe-receipt.json` `same_sdk: true`, `config.engine: "av"`, `legacy_dispatch: 0`, `execution.engine: "av"`。
   - 合入 `master` 后补充重跑 `obligation_ledger` 发现 `m2-autoui.md` 因前置 `PLAN-1254` 改动产生哈希漂移（`680e59312035aa6e` -> `309da91f9d442bc3`），已在 `8f87f9fd6c` 重钉并验证 `master` 上 `obligation_ledger` **8/8 PASS**（`0.12s`）。
