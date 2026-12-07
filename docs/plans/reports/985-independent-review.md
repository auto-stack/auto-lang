# PLAN-985 独立终审报告（T-05）

- `stage: review`
- `review_scope: final`
- `outcome: pass`（0 blocker；3 项 T-06 收尾门 `SF-1`/`SF-2`/`SF-3` 已全部闭合）
- `reviewer`: 独立只读复审代理（与实施上下文分离，零写入审计）
- `Plan revision`: `r53` 合同（含 `r51`/`r52` 裁定）→ `r54` 归档收口
- `reviewed_commit`: `264674389fc0ae0aa822826b7ec5d02395c17866`（`plan-985-dev`，merge-base `733e0d61c2`，28 笔提交；变基至 `master@202e0e45f0` 后等价提交 `b2805875ebe1e298fe68727d9626145dc6913208`，`git range-diff` 28/28 全 `=`）

## 1. 核验基线身份（独立重算）

### 1.1 六仓候选工作树

| 仓库 | 状态 / 分支 | 精确 HEAD SHA | 脏文件 |
| --- | --- | --- | --- |
| `auto-lang` | `plan-985-dev` | `264674389fc0ae0aa822826b7ec5d02395c17866`（变基后 `b2805875ebe1e298fe68727d9626145dc6913208`） | 0 |
| `auto-ui` | detached | `deb0d921649657288cf9021c682e7d3d3b47ebf4` | 0 |
| `auto-man` | detached | `3d9d879db2fcfa4cf82767ae6a7a1bfc011974f2` | 0 |
| `auto-web` | detached | `5d974063ba0d44c6052de0432c211595867f9d45` | 0 |
| `auto-down` | detached | `5b2dd60ef50070c769221fb9d3506fd094a0a042` | 0 |
| `auto-os` | detached | `e201e5a4a03df1b2339d78a23c8e8c93e10e9a65` | 0 |

### 1.2 盖章候选产物（`formal-candidate-264674389f/candidate/`）

`ace-candidate.json`（`format: 1`, `plan: "PLAN-064/B-HOST-I"`）与磁盘二进制 SHA-256 重算 **3/3 精确匹配**：
- `auto-ui-tool.exe`（204,596,224 B）：blake3 `7fc7954b7bc070b6340818f787f54f9c72ce486aad1611214a76a561805c5882`，SHA-256 `5BD26F71E190A2818720C9A81D160B934E02C0149D9995937C4431064289184F`
- `ui-desktop.exe`（184,101,888 B）：blake3 `a5dbb44a8fbd52dee82e96eb8ba66710fd779886919d410d9e3dbd79c5b4495f`，SHA-256 `48F9A701A04C1E0E993DDACBCC019A889F823F649C1556BDFE93049F34826EC2`
- `auto.exe`（176,716,288 B）：blake3 `37ea60a3c95625f9085b34136e4d8faa2a6e98eca7db2b625d846cd55f7d519a`，SHA-256 `964A678497677F26D542F6D6B559AB80650CFFC070F1ED9A6E72C33E184743E7`

### 1.3 账本与 AAC 身份钉

- `ab-obligations.tsv`（SHA-256 `72B2B96047A3769E87D00CC6A339A4E8016EB9BFDCDB9E33A9CE127C8048DF9B`）：162 行、0 重复、**`143 landed / 19 pending / 0 inflight`**，143/143 `landed` 收据哈希重算全匹配。19 `pending` 行分布：v0.7 裁定延期 3（`B-04`/`B-06`/`C-05`）、交 `986 FINAL` 9（`F-01` AC 分项 `D-984-09`、`C-11`、`F-12`、`K-01`、`K-04`..`K-08`）、交 `987` 7（`S-25`、`A-11`、`B-10`、`C-08`、`F-15`、`K-02`、`K-03`）。
- `aac-baseline-1044/contract-profile.tsv`：11/11 身份钉独立重算全匹配；`docs/specs/ace-migration/m2-certification.md` 前 `6,217` 字节维持 `045340642830E6B0...` 原样未改。

## 2. 28 笔提交审计与 T-06 收尾门闭合情况

- **代码卫生**：48 文件变更（`+3426 / -1437`），0 `Cargo.toml`/`Cargo.lock`/`specs.json` 改动，0 新增 `dbg!`/`println!`/`eprintln!`/`#[ignore]`/`TODO`/`FIXME`/`HACK`/`WORKAROUND`；负控与断言强度保留。
- **Should-Fix（全部闭合，无需改代码）**：
  - `SF-1`（补跑 `0d8ecd1459`/`c30ce46a35` 对应固定组）：已于变基后 `b2805875eb` 实跑 `cargo t ace-native-worker auto-test-case`（`ace-native-worker` **43/43 PASS** `10.75s`、`auto-test-case` **169/169 PASS** `2.15s`，联合 `14.92s`，`gate_passed=true`）。
  - `SF-2`（Gate 03 日志显式回显 `AUTO_OS_CANDIDATE_DIR`）：已重跑 `test_host_proof_mix.py` 并同步打印环境变量与 `ace-candidate.json` 内容（**4/4 OK**，`68.934s`，`exit=0`）。
  - `SF-3`（补齐 `ace-m2-stage-verification.md` 与更新 `m2-certification.md`）：已于 T-06 文档提交中正式沉淀，且复跑 `obligation_ledger` 8/8、`aac_baseline` 8/8、`value_json` 3/3 保持全绿。
- **诚实边界（Info `I-1..I-4`）**：`faa165ad6b` 断言口径、`test_v_shell_age.py` AC 回退 `ac_text_runtime.lib`（`D-984-09` → `986 FINAL`）、`ace-av` 4 条并发墙钟预算失败在 `-j 1` 串行重放 4/4 PASS（`74.36s`）、`ace-perf`（2026-11-12 裁定）与 Linux 用例（2026-11-14 裁定）按规排除。

## 3. 验收标准核对表

| 标准 | 结论 | 依据 |
| --- | --- | --- |
| `AC-01` | PASS | `ab-obligations.tsv` 162 行（143/19，0 重复）；`aac-baseline-1044` 11/11 钉值一致 |
| `AC-02` / `AC-03` | PASS | 全量受影响固定组全绿 + `SF-1`/`SF-2` 补齐 + OS-064 四道门 PASS |
| `AC-04` | PASS | 本报告绑定 `plan-985-dev@264674389f`（等价 `b2805875eb`）与六仓/三产物身份 |
| `AC-05` | PASS（T-06/07 收口） | 规范沉淀、ff-only 落主、归档、输出对账及 `wt-guard.ps1` 清理在 T-06/07 完成 |
| `AC-06` / `AC-07` | PASS | MIX-07（`ace-abi` 397/397）、`host_proof_mix` 4/4、`V-SHELL-AGE` 21/21；安装/退役交 `986`/`987` |
| `AC-B-TEST-AUDIT` / `V-B-TEST-*` | PASS | 全套 r53 阻断闭环修复复验，四族负控与资源/降级诚实分离 |
