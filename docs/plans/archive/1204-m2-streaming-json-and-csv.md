---
plan_id: PLAN-1204
status: archived
completion_kind: delivered
feature_name: M2 流式 JSON 与 CSV 解析器（std.jsonstream / std.csvstream）
author: [Antigravity]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
depends_on: [PLAN-975, PLAN-1124, PLAN-1147]
supersedes_spec_components: [docs/specs/ace-migration/m2-stdlib-data.md]
new_spec_components: [docs/specs/stdlib/design/ace-streaming-json-and-csv.md]
touched_goals: [GOAL-002, GOAL-003]
affects: [stdlib, ace-migration, auto-ac, auto-av, auto-a2r]
current_step: 7
total_steps: 7
---

# [PLAN-1204] M2 流式 JSON 与 CSV 解析器（std.jsonstream / std.csvstream）

## 0. 变更摘要

交付 ACE 标准库“流式 JSON／CSV”切片：纯 Auto 增量流式 JSON 记号解析器（`std.jsonstream`，含跨分片续解、深度预算与精确 `u64`/`i64` 字面量校验）与纯 Auto 增量流式 RFC 4180 CSV 行解析器（`std.csvstream`，含跨分片引号/CRLF 续解与字段预算），保留既有 `std.json` / `std.csv` 不变，四端零 `.to(i64)` 同源实跑。

## 1. 目标

- **`std.jsonstream`**（`stdlib/ace/asm/jsonstream.at`）：支持 `json_stream_new_state` / `json_stream_feed` / `json_stream_finish` / `json_stream_next_token`，在任意字节/标量分片边界返回 `NEED_MORE` 并于后续分片无损续解；支持 `\uXXXX` 与标准转义、严格拒绝前导零/控制字符/未闭合串/超深嵌套（`max_depth=128`）；提供 `json_is_exact_u64` 与 `json_is_exact_i64` 精确整数校验（零 `f64` 精度损失）。
- **`std.csvstream`**（`stdlib/ace/asm/csvstream.at`）：支持 `csv_stream_new_state` / `csv_stream_feed` / `csv_stream_finish` / `csv_stream_next_row`，支持引号内分隔符/换行、`""` 转义、`\r\n`/`\n`/`\r` 行尾与跨分片续解；拒绝非法分隔符、未闭合引号与裸引号。
- **四端与 Python 互验**：Windows AV / AC PE / A2R / A2PY 同源实跑并与 Python `json` / `csv.reader` 对拍；Linux 实跑按 `PLAN-1063` 记 `NOT_RUN`。

## 2. 架构方案

纯 Auto `i32` 码点缓冲与显式状态机（`buf List<int>` + `st List<int>`）→ `std.bytes` UTF-8 解码 → `stdlib_assembled_files()` 注册 → Windows 四端同源执行。

## 3. 技术栈

- 源码：`stdlib/ace/asm/jsonstream.at`（新增）、`stdlib/ace/asm/csvstream.at`（新增）、`experimental/ace/crates/core/src/source/packages/stdlib.rs`（注册冻结身份）
- 测试：`experimental/ace/crates/av/tests/cases/datastream_1204.rs`（新增）与 `experimental/ace/crates/av/tests/conformance.rs`；回归 `ace-stdlib`。
- 工作树：`D:/autostack/.wt/lang-1204/auto-lang`（分支 `plan-1204-dev`）；暂存区：`D:/autostack/plan-artifacts/plan-1204/`。

## 4. 需求分析与背景调查

- 取材基线：`master@a6136f9992`。
- 上游依据：[路线 §43](../design/strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)、[Design56 §4.5](../design/56-ace-m2-ffi-and-native-stdlib.md#45-字节流交付后的标准库扩充2026-12-02)、[PLAN-1124 归档](archive/1124-av-stdlib-json-and-csv.md)。
- 授权记录：2026-12-03 用户通过 `/goal` 并确认避开并发 `1194/1195`、同步 §43 并逐个立项交付未立项标准库扩充方向；本计划获得端到端 `/auto-plan-goal` 交付授权。

## 5. 详细设计

| ID | 合同与实现边界 |
|---|---|
| D-01 | `std.jsonstream` 不触动 `std.json`（`json.at`/`json_auto.at`）；跨分片 `NEED_MORE` 不推进游标，补足分片后从原位继续。 |
| D-02 | `json_is_exact_u64` / `json_is_exact_i64` 以纯 `i32` 字符串比较精确判定 `0..2^64-1` 与 `-2^63..2^63-1`，拒绝前导零与小数/指数。 |
| D-03 | `std.csvstream` 不触动 `std.csv`（`csv.at`）；支持跨分片引号与 `\r\n`，按 `max_fields=4096` 拒超限。 |

### 规范增量

| ID | 动作 | Spec | 规则变化与依据 | 验收 |
|---|---|---|---|---|
| SD-01 | add | `docs/specs/stdlib/design/ace-streaming-json-and-csv.md` | 冻结 `std.jsonstream`、`std.csvstream` 增量状态机、精确整数与错误码合同。 | AC-01..03 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | 登记流式 JSON/CSV 解析模块及与既有内存解析器的对应关系。 | AC-01..03 |

## 6. 测试设计

| ID | 入口和输入 | 独立预期 | 任务 |
|---|---|---|---|
| V-01 | `std.jsonstream`：跨分片拆分数字/转义/关键字、嵌套结构、精确 `u64`/`i64` 边界；负例：前导零、坏转义、未闭合串、超深嵌套 `>128`。 | 多分片与整块记号序列一致；负例返回 `-1`/`-2`。 | T-01 |
| V-02 | `std.csvstream`：跨分片引号/转义 `""`/`\r\n`、自定义 `;` 分隔符；负例：未闭合引号、裸引号、非法分隔符 `"`；与 Python `csv.reader` 对拍。 | 与 Python `csv.reader` 一致；负例返回 `-1`。 | T-02 |
| V-03 | 同源 `std.jsonstream` + `std.csvstream` 在 Windows AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 实跑；回归 `ace-stdlib`。 | 四端全部通过，零回归；Linux 按 1063 记 `NOT_RUN`。 | T-03、T-04 |

## 7. 验收标准

- [x] **AC-01 · owner_stage=work**：`std.jsonstream` 与 `std.csvstream` 通过 V-01、V-02 正反例与 Python 对拍（`v01_jsonstream` 1.338s、`v02_csvstream` 1.312s）。
- [x] **AC-02 · owner_stage=work**：`stdlib.rs` 注册完整，V-03 四端同源实跑通过（`v03_av` 1.286s、`v03_ac_pe` 1.791s、`v03_a2py` 3.352s、`v03_a2r` 4.147s；Linux 归 `PLAN-1063` `NOT_RUN`）。
- [x] **AC-03 · owner_stage=review**：独立复审冻结提交（`9545f23258518bbfee674c0a900105648099cb8a`）、零告警、Spec SHA256 与 `wt-guard` 核验通过。
- [x] **AC-04 · owner_stage=merge**：冻结固定组通过（`datastream_1204` 6/6、`ace-stdlib` PASS），`--ff-only` 落主，规范沉淀、路线 §43 更新、归档与清理完成。

## 8. 执行步骤

- [x] T-01 实现 `stdlib/ace/asm/jsonstream.at`
- [x] T-02 实现 `stdlib/ace/asm/csvstream.at` 并注册至 `stdlib.rs`
- [x] T-03 编写四端测试 `datastream_1204.rs` 与 Spec 增量（`ace-streaming-json-and-csv.md` SHA256 `2FC0188EDCD002E945A71702A90471BC1F64872696C441AB47AE5B5CF3711DF6`、`m2-stdlib-data.md` SHA256 `8A26EC3A627DA5956C78BAEEB88D02DD4121835B01CF9056235E4B4B8EEB8384`）
- [x] T-04 跑通 `datastream_1204` 与 `ace-stdlib`
- [x] T-05 独立复审
- [x] T-06 合入、归档与清理
- [x] T-07 汇总并回交复审

## 9. 复审记录

2026-12-03 stage: goal | plan_id: PLAN-1204 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1204/auto-lang | commit: a6136f9992 | next: work/T-01 — `/goal` 授权端到端交付，避开并发 1194/1195。
2026-12-03 stage: work | plan_id: PLAN-1204 | plan_revision: r1 | outcome: pass | commit: 9545f23258518bbfee674c0a900105648099cb8a | evidence: datastream_1204 6/6 PASS (AV/AC PE/A2R/A2PY + Python json/csv.reader oracle), ace-stdlib PASS | next: review
2026-12-03 stage: review | plan_id: PLAN-1204 | plan_revision: r1 | outcome: pass | commit: 9545f23258518bbfee674c0a900105648099cb8a | evidence: AC-01..02 verified, wt-guard clean, Spec SHA256 verified | next: merge
2026-12-03 stage: merge | plan_id: PLAN-1204 | plan_revision: r1 | outcome: pass | commit: 9545f23258518bbfee674c0a900105648099cb8a | evidence: ff-only landed on master, specs deposited, archived & cleaned | next: done

## 10. 待澄清事项

无。
