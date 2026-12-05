---
plan_id: PLAN-1250
status: archived
feature_name: ace-a2x-rich-foreign-bridge-and-a2py-c-provider
author:
  - antigravity
created_at: 2026-12-05
updated_at: 2026-12-05

supersedes_spec_components: []
new_spec_components:
  - ace-a2x-rust/rich-foreign-bridge
  - ace-a2x-python/rich-foreign-bridge-c-provider
touched_goals: []

affects:
  - experimental/ace/crates/a2x-rust/src/foreign_bridge.rs
  - experimental/ace/crates/a2x-python/src/foreign_bridge.rs
current_step: 6
total_steps: 6
---

# [PLAN-1250] Wave 7-C 切片 2：A2R/A2PY 富 `ResourceSig` 外语桥与 A2PY `use.c` C Provider 全闭环（彻底关闭 `D-1169-02`）

## 变更摘要

1. **A2R 外语桥升级（`a2x-rust/src/foreign_bridge.rs`、`lower.rs`、`lower_coll.rs`）**：
   - 按 `res.params` 声明顺序精确展开参数（修复 `ViewText` 非首参时的参数重排缺陷、0 参函数多余 `_pad: u8`、fallible 尾逗号）。
   - 放开多 `ViewText`、任意数量标量、0 参函数、`ResKind::Handle { .. }`（`i32 <-> i64`）支持；保留 `Rec`/`Callback`/`OutBytes`/`BufViewI64`/`I64` 的 `a2r.foreign-unsupported` 拒绝。
   - 支持全量 `Pure { I32 | Bool | I64 | U64 | Handle }` 与 `Fallible { out: None | Some(I32 | Bool | I64 | U64 | Handle) }`，其中 `I64`/`U64`/`Handle` 返回值执行 `i32::try_from` 溢出检查（`AutoTrap::Overflow`）。
   - `lower.rs` 与 `lower_coll.rs` 同步识别 `Fallible { out: Some(Bool) }` 的 `bool` 返回类型。
2. **A2PY 外语桥升级与动态 C Provider 装载（`a2x-python/src/foreign_bridge.rs`）**：
   - 将硬编码 `"f0_text_provider.dll"` 替换为按 `decl.provider` 动态解析 `_a2x_load_foreign_dll(provider)`（依次查找 `<provider>_provider.dll` 与 `<provider>.dll` 并缓存）。
   - 对齐 A2R 富 `ResourceSig` 域：精确参数序、多 `ViewText`（兼容 `bytes`/`str`）、`I32`/`Bool`/`Handle`、0 参函数、受检 32 位有符号返回溢出（`OverflowError`）及 `Rec` 等保持 `a2py.foreign-authority` 拒绝。
3. **验证与全闭环**：
   - 新增 A2R 真实 `rustc --edition 2021` 测试、A2PY 单测与 `a2x-worker` `run-py` 真实 `use.c parity1093_c` 端到端测试（含篡改 DLL 负控），彻底关闭 `D-1169-02`（A2R + A2PY 双车道）。

## 执行步骤

- [x] **T-01**: 分配 `PLAN-1250`，提交 `.next-id` 与计划文档，建组 worktree `D:/autostack/.wt/lang-1250/{auto-lang, auto-down}` 与 `D:/autostack/plan-artifacts/plan-1250/`
- [x] **T-02**: 升级 `a2x-rust/src/foreign_bridge.rs`、`lower.rs` 与 `lower_coll.rs`
- [x] **T-03**: 升级 `a2x-python/src/foreign_bridge.rs`（动态多 provider DLL 装载 + 富 `ResourceSig`）
- [x] **T-04**: 补齐 A2R/A2PY 富外语桥测试与 `a2x-worker` `run-py` `use.c parity1093_c` E2E 测试，跑通 `ace-a2x-rust`、`ace-a2x-python`、`ace-abi`（`f0_*`/`source_foreign`）、`ace-a2x-worker` 与 `cargo t ace-a2x`
- [x] **T-05**: 更新 `docs/design/74-ace-stdlib-phase2-wave5-to-wave7.md`，提交 `plan-1250-dev` 并通过独立 `research` 复审
- [x] **T-06**: 合入 `master`、归档 `PLAN-1250` 并清理 worktree 与 `plan-artifacts/plan-1250/`

## 复审记录

- **独立复审结论**：`VERDICT: PASS`（`research` 独立复审，对照 `plan-1250-dev@00648c199c`）。
- **验证摘要**：
  - `cargo test -p ace-a2x-rust`（含 `a2r_rich_foreign_bridge_1250` 2/2）：全部通过。
  - `cargo test -p ace-a2x-python`（含 `foreign_bridge::tests_1250` 2/2）：全部通过。
  - `cargo test -p ace-a2x-worker --test conformance plan1248`：1 passed, 0 failed（同时覆盖 A2R `run-language` 与 A2PY `run-py` 的 `use.c parity1093_c` -> `value:5` 及篡改 DLL 负控）。
  - `cargo test -p ace-abi --test conformance f0_a2py` / `f0_axr` / `f0_t15` / `source_foreign -- --test-threads=1 --skip performance`（`source_foreign` 35 passed, 0 failed）：全部通过。
  - `cargo t ace-a2x`：`PASS: ace-a2x`。
- **债务闭环**：`D-1169-02` 已在 **A2R 与 A2PY 双车道彻底关闭**；`KNOWN-DEBT-AND-RISKS.md` 因 `master` 存在并行未提交改动，未在本计划内触碰。
