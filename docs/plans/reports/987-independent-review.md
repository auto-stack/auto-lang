# PLAN-987 独立复审报告（T-05）

- **复审日期**：2026-12-07
- **复审结论**：**`approved`**
- **复审角色**：Independent PLAN-987 Final Reviewer（只读核验）

## 1. 冻结 Worktree 提交基线（全数 `dirty=0`）

| 仓库 | 冻结 SHA（复审时点） | 合入 `master`/`main` 后 SHA |
|---|---|---|
| `auto-lang` | `11e134637172f32ab563923daa4a57501e843746` | `e963353073`（rebase 后 `--ff-only`） |
| `auto-man` | `a517f04999ca394a3a3d252294fe88b48c3b3e3c` | `a517f04` |
| `auto-musk` | `d6b0abd19eeb4b47c323d93b9c46e6388abe0ede` | `d6b0abd` |
| `auto-ui` | `a0d743d76f379d1a100b54a40b0e0588523d0ba6` | `a0d743d7`（`master` ref fast-forward） |

## 2. 逐项核验结论

1. **跨仓退役与中立保留边界**：
   - `auto-lang`：删除 `crates/auto-vm`、从根 `Cargo.toml` 移除成员、移除 `scripts/test-groups.toml` `auto-vm` 组；新增 `experimental/ace/crates/m2-build/tests/retirement_gate_987.rs`；中立 crate（`a2r-std`/`auto-atom`/`auto-val`/`auto-text-core`/`auto-media-core`/`auto-terminal-core`/`auto-bindgen`）完整保留。
   - `auto-man`：`crates/auto/Cargo.toml` 将 `ace-candidate` 纳入 `default`；`asset.rs` 移除 `AutoInterpreter`（`A-11`）；`template_engine.rs` 默认启用 ACE 模板配置；`cmd_trans.rs` 默认拒绝 `gd`/`tscn`/`godot`。
   - `auto-musk`：删除 `vm_backend.rs` 与 `lib.rs` 导出，`main.rs` 对 `MUSK_BACKEND=vm` 具名拒绝 `musk.backend/vm-retired`（`D-984-10`），同步 `backend/Cargo.lock`。
   - `auto-ui`：删除 681 文件 `experimental/autographics-auto-driver/sdk/frozen/` 并写入 `sdk/RETIRED.md`（`K-02`/`C-08`/`UK-06`）。
2. **规范与义务账本**：
   - `docs/specs/ace-migration/m2-retirement.md`（`sha256[:16] = 9023a03ca21b4534`）、`replacement-scope-and-evidence.md`、`backend-assembly.md` 与 `auto-bindgen/project.md` 一致。
   - `ab-obligations.tsv` 为纯 LF 行尾，162 行共 **`159 landed / 3 pending / 0 inflight`**（仅余 `B-04`/`B-06`/`C-05`），7 项 PLAN-987 行（`S-25`/`A-11`/`B-10`/`C-08`/`F-15`/`K-02`/`K-03`）锚定 `m2-retirement.md:9023a03ca21b4534`。
   - Linux 标准库验证诚实标记为 `deferred-required / NOT_RUN (owner=PLAN-1063)`。
3. **测试与实机证据**：
   - `run-y2vsnqh1/results.json`：4 固定组全 PASS（`infra-fixed` 113、`ace-m2-build` 69、`generated-delivery-controls` 15、`integration` 3433），5 个 `p987_*` 单测耗时 `0.017s`–`9.975s`（均 `<= 10.000s`）。
   - `run_p987_e2e.py` 全绿（不设 `AUTO_ACE_CANDIDATE=1`）；`master` 复验 `obligation_ledger` **8/8 PASS**（`0.14s`）。
