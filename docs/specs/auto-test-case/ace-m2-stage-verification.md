# ACE M2 阶段验收与义务认证规范

> 适用范围：ACE M2-A / M2-B 阶段认证、义务矩阵守卫、AAC 基线前缀保护、准入负控与六仓同版候选盖章契约。
> 来源：[PLAN-985](../../plans/archive/985-ace-m2-certification.md)、[m2-certification.md](../ace-migration/m2-certification.md)、[985 独立复审报告](../../plans/reports/985-independent-review.md)。

## 1. 义务账本契约（`autolang.ab-obligations/1`）

- **唯一载体**：`crates/auto-lang/test/cases/ace-m2/m2-cert-985/ab-obligations.tsv`（162 行冻结分母）。
- **守卫**：`cargo test --locked --offline -p auto-lang-core --lib obligation_ledger`（8 项全绿）：
  - **完整性与唯一性**：缺失任意冻结行或出现重复 `row_id` 必红（禁止缩分母）。
  - **收据锚定**：`evidence_state=landed` 必须锚定 `docs/specs/` 或 `docs/plans/archive/` 下的真实文件，且 `<path>:<sha16>` 前缀与当前文件 SHA-256 严格一致；源码或测试自报 PASS 永不充当 `landed` 收据。
  - **诚实挂起**：`pending` 与 `inflight` 行的 `evidence_ref` 必须为空（禁止证据膨胀）；`user-deferred` 仅允许白名单 `B-04`、`B-06`（`C-05` 按冻结词表保留 `product-B`/`pending`，由 `m2-certification.md` 记录 v0.7 用户裁定延期）。

## 2. AAC 基线与 M2-A 前缀保护（`autolang.aac-baseline/1`）

- **唯一载体**：`crates/auto-lang/test/cases/ace-m2/aac-baseline-1044/contract-profile.tsv`（11 条身份钉 + 冻结配置文件/资源预算）。
- **守卫**：`cargo test --locked --offline -p auto-lang-core --lib aac_baseline`（8 项全绿）：
  - **6217 字节 A 收据前缀规则**：`docs/specs/ace-migration/m2-certification.md` 的前 `6,217` 字节（第 1–88 行，SHA-256 `045340642830E6B0941B7B743B7410F3E61680CC6901661F10BBD7593E767665`）为 `PLAN-985 T-A05`（`95c7fbad8`）的冻结 M2-A 收据。后续 M2-B 认证与交接增量**只能追加在文件末尾**，禁止改写前 6,217 字节。
  - 其余 10 条身份钉（Design59、Roadmap、source-mod、source-hir、mir、source-query、grammar、spec-ac-project、spec-hir-stage、spec-abi）按 `path:sha16` 校验，任何正式输入变更必须经独立核准后同步重钉。

## 3. 父侧准入负控与进程隔离

- **父侧独立裁判（`m2-cover-985` / `ace_m2_p985_cover`）**：测试预备与父侧裁判与 worker 隔离，worker 不见期望值。四族准入负控必须保持可区分失败：
  1. 陈旧身份 / 旧二进制；
  2. `emit` 冒 `run`（golden 漂移或 kind 混淆）；
  3. 假 `worker PASS`（错误 oracle 必须指向具体轴）；
  4. `timeout` / `infra` 故障不得伪装为语言负例。
- **Windows 子进程与资源 containment**：测试驱动调用 `rustc` / MSVC 链接器必须受控于 Windows Job Object（如 `ace_core::link::run_deadlined_split`），防止 `vctip.exe` 等后台子进程泄漏导致 meter 超时（exit 124）。
- **双台账分离**：义务账本完成率（`143 landed / 19 pending`）与固定测试组执行终态（`executed` / `excluded` / `skipped` / `gate_passed` / 串行重放）分开记账，不互相冲销。

## 4. 六仓同版候选盖章与 OS-064 门禁

- 候选工具包（`auto-ui-tool.exe`、`ui-desktop.exe`、`auto.exe`）须在六仓 clean 检出上以 `--locked --offline` 构建并通过 `ui-desktop.exe --ace-stamp-candidate` 生成 `ace-candidate.json`（`format: 1`，blake3 清单）。
- 消费候选执行 OS-064 四道门时，必须显式绑定 `AUTO_OS_CANDIDATE_DIR` 并在日志中留存路径与 `ace-candidate.json` 摘要，防止回落主检出陈旧 `.auto/ace-candidate/`。
- `ace-perf`（2026-11-12 裁定）与 Linux/WSL 用例（2026-11-14 裁定）按仓规具名排除，不计入 Windows 候选门禁，亦不充作 PASS。
