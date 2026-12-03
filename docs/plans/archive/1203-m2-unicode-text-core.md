---
plan_id: PLAN-1203
status: archived
completion_kind: delivered
feature_name: M2 Unicode 文本核心：分类、大小写折叠与归一化
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-972, PLAN-1064]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-core.md]
new_spec_components: [docs/specs/stdlib/design/ace-unicode-text.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-ac, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1203] M2 Unicode 文本核心：分类、大小写折叠与归一化

## 0. 变更摘要

交付 ACE 标准库“Unicode 文本”核心（`std.unicode`）：钉版 Unicode `16.0.0` 离线生成器 `scripts/gen_unicode_tables.py` 生成纯 Auto `stdlib/ace/asm/unicode.at`，提供全 Unicode 分类、1:1 与多标量大小写折叠（`case_fold_cp`/`case_fold_str`/`case_eq_unicode`）及 UAX #15 规范归一化（`NFD` / `NFC`，含算法 Hangul 音节与 Latin-1/Ext-A/B 组合表），四端零 `.to(i64)` 同源实跑。

## 1. 目标

- **钉版表数据与离线生成器**：`scripts/gen_unicode_tables.py` 锁定 Python `unicodedata` `16.0.0` 确定性生成 `stdlib/ace/asm/unicode.at`（纯 `i32` 算术，零 OS/外库依赖）。
- **标量/UTF-8 边界与分类**：明确 `scalar_count` vs `utf8_byte_len`、`is_valid_scalar`（拒代理项与越界码点）、`is_unicode_whitespace`、`is_unicode_digit`（`Nd`）、`is_unicode_letter`、`is_unicode_alnum`、`is_unicode_mark`、`combining_class`。
- **大小写映射与完整折叠**：`to_lower_cp`、`to_upper_cp`、`case_fold_cp`（含 `ß`→`"ss"`、`ẞ`→`"ss"`、`ﬁ`→`"fi"`、`ﬂ`→`"fl"`、`ς`→`σ`、`İ`→`i`+`U+0307`）、`case_fold_str`、`case_eq_unicode`。
- **UAX #15 归一化（NFD / NFC）**：算法 Hangul 音节分解/合成 + Latin 规范分解/排序/合成，`normalize_nfd` / `normalize_nfc` / `is_nfd` / `is_nfc`。
- **四端与 Python 互验**：Windows AV / AC PE / A2R / A2PY 同源实跑并与 Python `unicodedata` 16.0.0 对拍；Linux 实跑按 `PLAN-1063` 记 `NOT_RUN`。

## 2. 架构方案

`scripts/gen_unicode_tables.py`（Unicode 16.0.0）→ 静态纯 Auto 区间/映射函数 `stdlib/ace/asm/unicode.at`（复用 `std.bytes.utf8_len` / `byte_of` / `decode_utf8`）→ `stdlib_assembled_files()` 注册 → Windows 四端同源执行。

## 3. 技术栈

- 生成器：`scripts/gen_unicode_tables.py`
- 源码：`stdlib/ace/asm/unicode.at`（新增）、`experimental/ace/crates/core/src/source/packages/stdlib.rs`（注册冻结身份）
- 测试：`experimental/ace/crates/av/tests/cases/unicode_1203.rs`（新增）与 `experimental/ace/crates/av/tests/conformance.rs`；回归 `ace-stdlib`。
- 工作树：`D:/autostack/.wt/lang-1203/auto-lang`（分支 `plan-1203-dev`）；暂存区：`D:/autostack/plan-artifacts/plan-1203/`。

## 4. 需求分析与背景调查

- 取材基线：`master@0fc13ef8fd`。
- 上游依据：[路线 §43](../design/strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)、[Design56 §4.5](../design/56-ace-m2-ffi-and-native-stdlib.md#45-字节流交付后的标准库扩充2026-12-02)、[PLAN-972 归档](archive/972-ace-m2-stdlib-core.md)。
- 授权记录：2026-12-03 用户通过 `/goal` 并确认避开并发 `1194/1195`、同步 §43 并逐个立项交付未立项标准库扩充方向；本计划获得端到端 `/auto-plan-goal` 交付授权。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| D-01 | 钉版 Unicode `16.0.0`，生成文件无平台或运行时宿主表依赖。 |
| D-02 | 区分码点标量长度与 UTF-8 字节长度；非法标量（代理项 `0xD800..=0xDFFF` 或 `<0`/`>0x10FFFF`）由 `codepoints_to_utf8_bytes` 具名拒绝（`-1` 并清空 `out`）。 |
| D-03 | `case_fold_cp` 支持 1:N 折叠；`normalize_nfd`/`normalize_nfc` 实现 UAX #15 递归分解、CCC 稳定重排与 Hangul/Latin 合成，NFKC/NFKD 延后另案。 |

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-unicode-text.md` | 冻结 Unicode 16.0.0 分类、大小写折叠、NFD/NFC 合同与延迟边界。 | AC-01..03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-core.md` | 登记 `std.unicode` 并区分 `std.char` 的 ASCII 兼容面。 | AC-01..03 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | `std.unicode` 分类与标量/UTF-8 边界：ASCII、NBSP、全角空格、阿拉伯-印地/天城文数字、CJK、Hangul、Emoji、组合音符、代理项拒绝；与 Python `unicodedata` 对拍。 | 与 Python 16.0.0 逐项一致；非法标量返回 `-1`。 | T-02 |
| V-02 | `std.unicode` 大小写映射与完整折叠：Latin-1、Greek（含词尾 `ς`）、Cyrillic、`ß`/`ẞ`/`ﬁ`/`ﬂ`/`İ`；与 Python `str.casefold()` 对拍。 | 与 Python `.casefold()` 一致。 | T-02 |
| V-03 | `std.unicode` NFD/NFC：`é`、组合音符 CCC 重排、`한글` Hangul 算法分解/合成、幂等性；与 Python `unicodedata.normalize` 对拍。 | 与 Python `NFC`/`NFD` 逐码点一致。 | T-02 |
| V-04 | 同源 `std.unicode` 消费者在 Windows AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 实跑；回归 `ace-stdlib`。 | 四端全部通过，零回归；Linux 按 1063 记 `NOT_RUN`。 | T-03、T-04 |

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**：离线生成器与 `std.unicode` 通过 V-01、V-02、V-03 与 Python 互验（`v01` 14.663s、`v02` 19.385s、`v03` 16.070s）。
- [x] **AC-02 · owner_stage=work**：`stdlib.rs` 注册完整，V-04 四端同源实跑通过（`v04_av` 18.113s、`v04_a2py` 19.361s、`v04_ac_pe` 20.792s、`v04_a2r` 20.840s；Linux 归 `PLAN-1063` `NOT_RUN`）。
- [x] **AC-03 · owner_stage=review**：独立复审冻结提交（`9914a933d495eda88aa65e054a7fb20f9b4f5aff`）、零告警、Spec SHA256 与 `wt-guard` 核验通过。
- [x] **AC-04 · owner_stage=merge**：冻结固定组通过（`unicode_1203` 7/7、`ace-stdlib` PASS），`--ff-only` 落主，规范沉淀、路线 §43 更新、归档与清理完成。

## 8. 执行步骤

- [x] T-01 编写 `scripts/gen_unicode_tables.py`（钉版 16.0.0）
- [x] T-02 生成 `stdlib/ace/asm/unicode.at` 并注册至 `stdlib.rs`
- [x] T-03 编写四端测试 `unicode_1203.rs` 与 Spec 增量（`ace-unicode-text.md` SHA256 `DA7A50B501217834AB6A55D6366AFA3973B335FCE1E6D2970AEF1F9249B18955`、`m2-stdlib-core.md` SHA256 `23869F771C7FC5D855696F55D57A78E076F5ADDD41E48787391C24C63020A4AE`）
- [x] T-04 跑通 `unicode_1203` 与 `ace-stdlib`
- [x] T-05 独立复审
- [x] T-06 合入、归档与清理
- [x] T-07 汇总并回交复审

## 9. 复审记录

2026-12-03 stage: goal | plan_id: PLAN-1203 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1203/auto-lang | commit: 0fc13ef8fd | next: work/T-01 — `/goal` 授权端到端交付，避开并发 1194/1195。
2026-12-03 stage: work | plan_id: PLAN-1203 | plan_revision: r1 | outcome: pass | commit: 9914a933d495eda88aa65e054a7fb20f9b4f5aff | evidence: unicode_1203 7/7 PASS (AV/AC PE/A2R/A2PY + Python unicodedata 16.0.0 oracle), ace-stdlib PASS | next: review
2026-12-03 stage: review | plan_id: PLAN-1203 | plan_revision: r1 | outcome: pass | commit: 9914a933d495eda88aa65e054a7fb20f9b4f5aff | evidence: AC-01..02 verified, wt-guard clean, Spec SHA256 verified | next: merge
2026-12-03 stage: merge | plan_id: PLAN-1203 | plan_revision: r1 | outcome: pass | commit: 9914a933d495eda88aa65e054a7fb20f9b4f5aff | evidence: ff-only landed on master, specs deposited, archived & cleaned | next: done

## 10. 待澄清事项

无。
