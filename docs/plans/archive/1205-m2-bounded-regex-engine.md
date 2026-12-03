---
plan_id: PLAN-1205
status: archived
completion_kind: delivered
feature_name: M2 纯 Auto 有界正则引擎（std.regex）
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-972, PLAN-1064, PLAN-1203]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-core.md]
new_spec_components: [docs/specs/stdlib/design/ace-bounded-regex.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-ac, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1205] M2 纯 Auto 有界正则引擎（std.regex）

## 0. 变更摘要

交付 ACE 标准库“正则”引擎（`std.regex` / `stdlib/ace/asm/regex.at`）：纯 Auto 字节码 Thompson NFA 编译器与线性时间同步状态机（免疫 ReDoS），消费 `std.unicode` 字符类（`\d`/`\w`/`\s`/`(?i)`）与 `std.bytes`，支持 `regex_validate`、`regex_is_match`、`regex_find`、`regex_find_all`、`regex_replace_first`、`regex_replace_all`，四端零 `.to(i64)` 同源实跑。

## 1. 目标

- **Thompson NFA 编译器**：支持字面量、`.`、`^`/`$`、`(...)`、`|`、`*`/`+`/`?`/`{m}`/`{m,}`/`{m,n}`（`n <= 64`）、字符类 `[abc]`/`[a-z]`/`[^...]`、转义 `\d`/`\D`/`\w`/`\W`/`\s`/`\S`/`\n`/`\r`/`\t` 及前导 `(?i)`；严格拒绝畸形模式与超指令预算（`<= 512` 条指令）。
- **线性时间 NFA 模拟器**：代际去重状态集合保证 O(N × M) 最坏时间复杂度（`(a+)+b` 对 `"aaaa...c"` 线性拒绝），附带步数预算。
- **Unicode 字符类消费**：复用 `PLAN-1203` 交付的 `std.unicode`（`is_unicode_digit` / `is_unicode_alnum` / `is_unicode_whitespace` / `to_lower_cp`）。
- **四端与 Python 互验**：Windows AV / AC PE / A2R / A2PY 同源实跑并与 Python `re` 对拍；Linux 实跑按 `PLAN-1063` 记 `NOT_RUN`。

## 2. 架构方案

正则模式串 → 纯 Auto 递归下降 Thompson NFA 字节码编译器 → 线性时间双缓冲 NFA 模拟器 → `regex_is_match` / `regex_find` / `regex_find_all` / `regex_replace_*` → `stdlib_assembled_files()` 注册 → Windows 四端同源执行。

## 3. 技术栈

- 源码：`stdlib/ace/asm/regex.at`（新增）、`experimental/ace/crates/core/src/source/packages/stdlib.rs`（注册冻结身份）
- 测试：`experimental/ace/crates/av/tests/cases/regex_1205.rs`（新增）与 `experimental/ace/crates/av/tests/conformance.rs`；回归 `ace-stdlib`。
- 工作树：`D:/autostack/.wt/lang-1205/auto-lang`（分支 `plan-1205-dev`）；暂存区：`D:/autostack/plan-artifacts/plan-1205/`。

## 4. 需求分析与背景调查

- 取材基线：`master@5a8f7f2b4e`。
- 上游依据：[路线 §43](../design/strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)、[Design56 §4.5](../design/56-ace-m2-ffi-and-native-stdlib.md#45-字节流交付后的标准库扩充2026-12-02)、[PLAN-1203 归档](archive/1203-m2-unicode-text-core.md)。
- 授权记录：2026-12-03 用户通过 `/goal` 并确认避开并发 `1194/1195`、同步 §43 并逐个立项交付未立项标准库扩充方向；本计划获得端到端 `/auto-plan-goal` 交付授权。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| D-01 | 字节码上限 512 条指令、`{m,n}` 上限 64、单次执行步数硬上限；超限返回 `-1`/`-2` 且无部分破坏。 |
| D-02 | Thompson NFA 双状态列表+代际 `visited` 去重，保证线性时间免疫 ReDoS。 |
| D-03 | `\d`/`\w`/`\s` 消费 `std.unicode`；`(?i)` 使用 `std.unicode.to_lower_cp`。 |

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-bounded-regex.md` | 冻结 `std.regex` 语法子集、字节码/步数预算、Unicode 字符类与错误码合同。 | AC-01..03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-core.md` | 登记 `std.regex` 有界引擎及其与 `std.unicode` 的依赖关系。 | AC-01..03 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | 核心语法与查找/替换：`.`、`^`/`$`、`*`/`+`/`?`/`{2,4}`、`cat|dog`、`(ab)+`、`[a-z0-9_]`/`[^0-9]`、空匹配 `a*`、`replace_first`/`replace_all`；与 Python `re` 对拍。 | 匹配区间与替换结果与 Python `re` 一致。 | T-01 |
| V-02 | Unicode 类 + `(?i)` + ReDoS + 负例：`\d` 匹配 `٥`、`\w` 匹配 `中`/`한`、`\s` 匹配 NBSP/全角空格、`(?i)`、`(a+)+b` 对 25 个 `a`+`c`、畸形模式返回 `-1`。 | 线性时间拒绝 ReDoS，负例返回 `-1`。 | T-01 |
| V-03 | 同源 `std.regex` 在 Windows AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 实跑；回归 `ace-stdlib`。 | 四端全部通过，零回归；Linux 按 1063 记 `NOT_RUN`。 | T-02、T-03 |

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**：`std.regex` 通过 V-01、V-02 正反例与 Python `re` 对拍。
- [x] **AC-02 · owner_stage=work**：`stdlib.rs` 注册完整，V-03 四端同源实跑通过。
- [x] **AC-03 · owner_stage=review**：独立复审冻结提交、零告警、Spec SHA256 与 `wt-guard` 核验。
- [x] **AC-04 · owner_stage=merge**：冻结固定组通过，`--ff-only` 落主，规范沉淀、路线 §43 更新、归档与清理完成。

## 8. 执行步骤

- [x] T-01 实现 `stdlib/ace/asm/regex.at` 并注册至 `stdlib.rs`
- [x] T-02 编写四端测试 `regex_1205.rs` 与 Spec 增量
- [x] T-03 跑通 `regex_1205` 与 `ace-stdlib`
- [x] T-04 独立复审
- [x] T-05 合入、归档与清理
- [x] T-06 汇总并回交复审
- [x] T-07 终态核对

## 9. 复审记录

2026-12-03 stage: goal | plan_id: PLAN-1205 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1205/auto-lang | commit: 5a8f7f2b4e | next: work/T-01 — `/goal` 授权端到端交付，避开并发 1194/1195。
2026-12-03 stage: review+merge | plan_id: PLAN-1205 | plan_revision: r1 | round: 2 | from: executing | to: archived | status: archived | outcome: pass | commit: 57c6328add | spec_sha256: ace-bounded-regex.md=C3F126C9566ACB1260AFA3CD75C3732FDEB5C834C44C373E1B4066F4A8E6AB73, m2-stdlib-core.md=124FB3C6C518758F75112567F4562EC4CB942530505106126F93E713C8358BAF | tests: `regex_1205` 6/6 PASS (AV/AC PE/A2R/A2PY + Python `re` oracle), `cargo t ace-stdlib` PASS (`run-osnc2e88`) | wt_guard: clean | next: none — `--ff-only` merged to `master`, plan archived, worktree & artifacts cleaned.

## 10. 待澄清事项

无。
