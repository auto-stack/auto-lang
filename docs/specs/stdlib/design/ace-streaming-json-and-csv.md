---
spec_id: ace-streaming-json-and-csv
title: ACE 流式 JSON 与 CSV 解析器（std.jsonstream / std.csvstream）
status: active
plan: PLAN-1204
updated_at: 2026-12-03
---

# ACE 流式 JSON 与 CSV 解析器

## 1. 模块与分层

- `std.jsonstream`（`stdlib/ace/asm/jsonstream.at`，纯 Auto 装配集 `stdlib_assembled_files`）：纯 `i32` 增量流式 JSON 记号解析器与精确 `u64`/`i64` 字面量校验，无 OS 或外库依赖，不改动既有 `std.json`。
- `std.csvstream`（`stdlib/ace/asm/csvstream.at`，纯 Auto 装配集 `stdlib_assembled_files`）：纯 `i32` 增量流式 RFC 4180 CSV 行解析器，不改动既有 `std.csv`。

## 2. `std.jsonstream` 合同

- 状态：`json_stream_new_state()` 返回 `[pos, finished, depth, max_depth=128, err_code]`；`json_stream_feed(buf, st, chunk)` 追加码点；`json_stream_finish(st)` 标记 EOF。
- `json_stream_next_token(buf, st, out_text)`：
  - 返回 `0=EOF`、`1=NEED_MORE`（不推进 `pos`）、`2={`, `3=}`, `4=[`, `5=]`, `6=STRING`（反转义后写入 `out_text`）、`7=NUMBER`（原字面量写入 `out_text`）、`8=TRUE`, `9=FALSE`, `10=NULL`, `11=:`、`12=,`、`-1=SYNTAX_ERR`、`-2=BUDGET_ERR`（`depth > max_depth`）。
  - 拒绝未转义控制字符、非法转义、前导零、未闭合串/容器与不匹配闭合符。
- 精确整数校验：`json_is_exact_u64(lex)`（`0..=18446744073709551615`）与 `json_is_exact_i64(lex)`（`-9223372036854775808..=9223372036854775807`），纯十进制字符串范围校验，零 `f64` 精度损失。

## 3. `std.csvstream` 合同

- 状态：`csv_stream_new_state(delim_cp)` 返回 `[pos, finished, delim_cp, max_fields=4096, err_code]`（拒绝 `"`、`\n`、`\r` 与非法标量作分隔符）。
- `csv_stream_next_row(buf, st, out_fields)`：返回 `1=ROW`、`0=EOF`、`2=NEED_MORE`（不推进 `pos`）、`-1=SYNTAX_ERR`（未闭合引号、裸引号、闭引号后杂字符）、`-2=BUDGET_ERR`（字段数超 `max_fields`）。支持跨分片引号、`""` 转义与 `\r\n`/`\n`/`\r`。

## 4. 平台与后端覆盖

- Windows：`std.jsonstream` 与 `std.csvstream` 在 AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 四端同源实跑通过。
- Linux：按 `PLAN-1063` 移交专用 Linux 环境执行，当前记为 `NOT_RUN`。
