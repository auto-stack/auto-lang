---
spec_id: ace-bounded-regex
title: ACE 纯 Auto 有界正则引擎（std.regex）
status: active
plan: PLAN-1205
updated_at: 2026-12-03
---

# ACE 纯 Auto 有界正则引擎

## 1. 模块与依赖

- `std.regex`（`stdlib/ace/asm/regex.at`，纯 Auto 装配集 `stdlib_assembled_files`）：纯 `i32` Thompson NFA 字节码编译器与线性时间同步状态机，消费 `std.unicode`（Unicode 16.0.0 分类与大小写映射）及 `std.bytes`，无 OS 或外部正则库依赖。

## 2. 支持语法与预算

- **支持语法**：字面量、`.`（除 `\n`）、锚点 `^` / `$`、分组 `(...)`、分支 `|`、量词 `*`/`+`/`?`/`{m}`/`{m,}`/`{m,n}`（`n <= 64`）、字符类 `[abc]`/`[a-z]`/`[^...]`、转义 `\d`/`\D`/`\w`/`\W`/`\s`/`\S`/`\n`/`\r`/`\t` 及前导 `(?i)`。
- **预算与复杂度**：字节码上限 `512` 条指令；单次模拟步数上限 `200,000` 步；代际去重保证 O(N × M) 最坏时间复杂度（免疫 ReDoS）。畸形模式或超指令预算返回 `-1`；超模拟步数返回 `-2`。

## 3. 公开接口

- `regex_validate(pattern Str) int`
- `regex_is_match(pattern Str, text Str) int`
- `regex_find(pattern Str, text Str, out_span List<int>) int`
- `regex_find_all(pattern Str, text Str, out_spans List<int>) int`
- `regex_replace_first(pattern Str, text Str, repl Str) Str`
- `regex_replace_all(pattern Str, text Str, repl Str) Str`

## 4. 平台与后端覆盖

- Windows：`std.regex` 在 AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 四端同源实跑通过，并与 Python `re` 对拍通过。
- Linux：按 `PLAN-1063` 移交专用 Linux 环境执行，当前记为 `NOT_RUN`。
