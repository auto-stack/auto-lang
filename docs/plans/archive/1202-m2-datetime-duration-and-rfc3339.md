---
plan_id: PLAN-1202
status: archived
completion_kind: delivered
feature_name: M2 脚本常用库首片：Duration、UTC 日期时间与 RFC 3339
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-973, PLAN-1064]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-core.md]
new_spec_components: [docs/specs/stdlib/design/ace-datetime-and-duration.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-ac, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1202] M2 脚本常用库首片：Duration、UTC 日期时间与 RFC 3339

## 0. 变更摘要

交付 ACE 标准库“脚本常用库”首片：纯 Auto Duration、UTC 日期时间（Gregorian 历法/闰年/星期/年积日/epoch 天与毫秒）及 RFC 3339 格式化与解析（`std.datetime`），并在 `std.time` 补充 `now_rfc3339_utc()`，复用 `PLAN-973` 交付的 `pf_now_ms()` 平台时钟端口。

## 1. 目标

- **纯 Auto 日历、Duration 与 UTC 日期时间**（`std.datetime` / `stdlib/ace/asm/datetime.at`）：采用纯 `i32` 算术（零 `.to(i64)` 依赖），在 Windows AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 四端同源运行。
- **RFC 3339 格式化与解析**：`rfc3339_format_utc` 输出标准 `YYYY-MM-DDTHH:MM:SSZ` 或 `.mmmZ`；`rfc3339_parse_utc` 支持 `T`/`t`/空格分隔、1..9 位小数秒归一化、以及 `Z`/`z`/`+HH:MM`/`-HH:MM` 时区偏移换算至 UTC，严格拒绝非法闰日/月/时分秒/偏移/尾随字符。
- **`std.time` 实时时钟桥**（`stdlib/ace/sys/time.at`）：保留既有 `now_ms` / `now_sec` / `mono_ms` / `sleep_ms` / `now` 全部语义，新增 `now_rfc3339_utc() Str`。
- **四端与 Python 互验**：与 Python `datetime` / `timedelta` / `fromisoformat` 对拍，Linux 实跑按 `PLAN-1063` 记为 `NOT_RUN`。

## 2. 架构方案

纯 Auto `i32` 历法与毫秒归一化核心（Howard Hinnant 公历算法 + `[days, ms_of_day]` 二元组避免 `i32` 溢出）→ `std.datetime`（纯 Auto 装配集 `stdlib_assembled_files`）→ `std.time.now_rfc3339_utc()`（薄时钟端口 `pf_now_ms()` 转 `[days, ms_of_day]` 后调用 `std.datetime`）。

## 3. 技术栈

- 源码：`stdlib/ace/asm/datetime.at`（新增）、`stdlib/ace/sys/time.at`（新增 `now_rfc3339_utc`）、`experimental/ace/crates/core/src/source/packages/stdlib.rs`（注册冻结身份）。
- 测试：`experimental/ace/crates/av/tests/cases/datetime_1202.rs`（新增）与 `experimental/ace/crates/av/tests/conformance.rs`；回归 `ace-stdlib`。
- 工作树：`D:/autostack/.wt/lang-1202/auto-lang`（分支 `plan-1202-dev`）；暂存区：`D:/autostack/plan-artifacts/plan-1202/`。

## 4. 需求分析与背景调查

- 取材基线：`master@70ecb8c249`。
- 上游依据：[路线 §43](../design/strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)、[Design56 §4.5](../design/56-ace-m2-ffi-and-native-stdlib.md#45-字节流交付后的标准库扩充2026-12-02)、[PLAN-973 归档](archive/973-ace-m2-stdlib-io.md)。
- 授权记录：2026-12-03 用户通过 `/goal` 并确认避开并发 `1194/1195`、同步 §43 并逐个立项交付未立项标准库扩充方向；本计划获得端到端 `/auto-plan-goal` 交付授权。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| D-01 | 公历历法覆盖 `1..=9999` 年，使用 Howard Hinnant 精确算法：`days_from_civil(1970, 1, 1) == 0`，`days_from_civil(1969, 12, 31) == -1`，`weekday_from_days(0) == 4`（周四）。 |
| D-02 | `Duration` 表示为归一化 `[days, ms_of_day]`（`0 <= ms_of_day < 86400000`），支持负时长与加减比较及 ISO-8601 `duration_format_iso`。 |
| D-03 | `DateTime` 表示为 UTC `[year, month, day, hour, minute, second, ms]`；`rfc3339_parse_utc` 拒绝非法日期、无效时区、非数字或尾随字符并在失败时清空 `out`。 |
| D-04 | `std.time.now_rfc3339_utc()` 使用 `pf_now_ms()` 拆分为 `(days, ms_of_day)` 并调用 `std.datetime` 格式化，不改变已有函数签名。 |

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-datetime-and-duration.md` | 冻结 `std.datetime` 日历、Duration、UTC DateTime 与 RFC 3339 合同及边界。 | AC-01..03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-core.md` | 登记 `std.datetime` 与 `std.time.now_rfc3339_utc` 能力。 | AC-01..03 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | `std.datetime` 历法与 Duration：闰年/平年边界（1900/1970/2000/2024/2100/2400/9999）、1970 前日期、星期、年积日、正负 Duration 加减比较与 ISO 格式化；与 Python `datetime.date` / `timedelta` 对拍。 | 与 Python 预言机逐项一致。 | T-02 |
| V-02 | `std.datetime` RFC 3339 解析/格式化：Z/z/+08:00/-05:30/+23:59/-23:59 跨日跨月跨闰年换算、1/3/6/9 位小数秒、空格/t 分隔；负例：`2025-02-29`、13 月、31 日、24 时、`+24:00`、缺时区、尾随字符、空串；与 Python `fromisoformat` 对拍。 | 合法项 UTC 换算与 Python 一致；负例均拒绝并清空 `out`。 | T-02 |
| V-03 | `std.time.now_rfc3339_utc()` 实时时钟冒烟：生成当前 UTC 字符串并用 `rfc3339_parse_utc` 回读，断言年份 >= 2025。 | 解析返回 0 且年份合理。 | T-03 |
| V-04 | 同源 `std.datetime` 消费者在 Windows AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 实跑；回归 `ace-stdlib`。 | 四端全部通过，零回归；Linux 按 1063 记 `NOT_RUN`。 | T-04、T-05 |

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**：`std.datetime` 通过 V-01、V-02 全部正反例与 Python 互验（`v01_calendar_and_duration_av` 1.304s、`v02_rfc3339_and_python_oracle_av` 1.271s）。
- [x] **AC-02 · owner_stage=work**：`std.time.now_rfc3339_utc()` 通过 V-03（`v03_live_clock_now_rfc3339_utc_av` 1.315s）。
- [x] **AC-03 · owner_stage=work**：`stdlib.rs` 注册完整，V-04 四端同源实跑通过（`v04_av` 1.301s、`v04_a2py` 3.257s、`v04_a2r` 4.030s、`v04_ac_pe` 4.803s；Linux 归 `PLAN-1063` `NOT_RUN`）。
- [x] **AC-04 · owner_stage=review**：独立复审冻结提交（`8819e1d4d06c88318f1e3ce838a920171c55d6ff`）、零告警、Spec SHA256 与 `wt-guard` 核验通过。
- [x] **AC-05 · owner_stage=merge**：冻结固定组通过（`datetime_1202` 7/7、`ace-stdlib` PASS），`--ff-only` 落主，规范沉淀、路线 §43 更新、归档与清理完成。

## 8. 执行步骤

- [x] T-01 冻结历法、Duration 与 RFC 3339 合同
- [x] T-02 实现 `stdlib/ace/asm/datetime.at`
- [x] T-03 扩展 `stdlib/ace/sys/time.at`（`now_rfc3339_utc`）
- [x] T-04 注册 `std.datetime` 至 `stdlib.rs`
- [x] T-05 四端测试、Python 互验与 Spec 增量（`ace-datetime-and-duration.md` SHA256 `E726B4ADB946E5BDD7E0F825CB64C0879047F273A27264EDED8EAB0DF80AF8A8`、`m2-stdlib-core.md` SHA256 `D9209E7342C8AA40DAB69935FC33AE6B56FD0C2EADC95B93219393FB86AA197F`）
- [x] T-06 独立复审
- [x] T-07 合入、归档与清理

## 9. 复审记录

2026-12-03 stage: goal | plan_id: PLAN-1202 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1202/auto-lang | commit: 70ecb8c249 | next: work/T-01 — `/goal` 授权端到端交付，避开并发 1194/1195。
2026-12-03 stage: work | plan_id: PLAN-1202 | plan_revision: r1 | outcome: pass | commit: 8819e1d4d06c88318f1e3ce838a920171c55d6ff | evidence: datetime_1202 7/7 PASS (AV/AC PE/A2R/A2PY + Python oracle), ace-stdlib PASS | next: review
2026-12-03 stage: review | plan_id: PLAN-1202 | plan_revision: r1 | outcome: pass | commit: 8819e1d4d06c88318f1e3ce838a920171c55d6ff | evidence: AC-01..03 verified, wt-guard clean, Spec SHA256 verified | next: merge
2026-12-03 stage: merge | plan_id: PLAN-1202 | plan_revision: r1 | outcome: pass | commit: 8819e1d4d06c88318f1e3ce838a920171c55d6ff | evidence: ff-only landed on master, specs deposited, archived & cleaned | next: done

## 10. 待澄清事项

无。
