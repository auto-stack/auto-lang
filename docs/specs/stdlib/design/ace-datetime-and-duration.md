---
spec_id: ace-datetime-and-duration
title: ACE 纯 Auto Duration、UTC 日期时间与 RFC 3339（std.datetime / std.time）
status: active
plan: PLAN-1202
updated_at: 2026-12-03
---

# ACE 纯 Auto Duration、UTC 日期时间与 RFC 3339

## 1. 模块与分层

- `std.datetime`（`stdlib/ace/asm/datetime.at`，纯 Auto 装配集 `stdlib_assembled_files`）：纯 `i32` 算术实现的公历历法、归一化 `Duration`、UTC `DateTime` 与 RFC 3339 格式化/解析，无任何 OS 或外部 C/Rust 依赖。
- `std.time.now_rfc3339_utc`（`stdlib/ace/sys/time.at`，系统库装配集 `stdlib_sys_files`）：读取 `pf_now_ms()` 并将当前 UTC 时间格式化为 RFC 3339 字符串。

## 2. 公历历法（`1..=9999` 年）

- `is_leap_year(year int) bool`：公历闰年判定（400 年一闰、100 年不闰、4 年一闰；范围外返回 `false`）。
- `days_in_month(year int, month int) int`：返回当月天数（非法年份或月份返回 `-1`）。
- `is_valid_date(year int, month int, day int) bool`：校验公历日期合法性。
- `days_from_civil(year int, month int, day int) int`：基于 Howard Hinnant 公历算法计算相对 `1970-01-01`（`0`）的天数（`1969-12-31 -> -1`）。
- `civil_from_days(z int, out List<int>) int`：将相对 `1970-01-01` 的天数反算为 `[year, month, day]`；超出 `1..=9999` 年返回 `-1` 并清空 `out`。
- `weekday_from_days(z int) int`：返回 `0=Sunday .. 6=Saturday`（`1970-01-01 -> 4=Thursday`）。
- `day_of_year(year int, month int, day int) int`：返回 `1..=366` 年积日，非法日期返回 `-1`。

## 3. 归一化 Duration（`[days, ms_of_day]`）

- 不变量：`0 <= ms_of_day < 86400000`；负时长由负 `days` 与非负 `ms_of_day` 表示（如 `-5s` 为 `[-1, 86395000]`）。
- 入口：`duration_from_ms`、`duration_from_secs`、`duration_from_hms_ms`、`duration_days`、`duration_ms_of_day`、`duration_add`、`duration_sub`、`duration_cmp`、`duration_total_secs`、`duration_format_iso`。

## 4. UTC DateTime 与 RFC 3339

- 表示：`[year, month, day, hour, minute, second, ms]`。
- 运算：`datetime_is_valid`、`datetime_to_epoch_parts`、`datetime_from_epoch_parts`、`datetime_add_duration`、`datetime_diff`、`datetime_cmp`。
- 格式化：`rfc3339_format_utc(dt)` 在 `ms == 0` 时输出 `YYYY-MM-DDTHH:MM:SSZ`，`ms > 0` 时输出 `YYYY-MM-DDTHH:MM:SS.mmmZ`；非法输入返回 `""`。
- 解析：`rfc3339_parse_utc(s, out)` 接受 `T`/`t`/空格分隔、1..9 位小数秒（截断/缩放至毫秒）及 `Z`/`z`/`+HH:MM`/`-HH:MM` 时区偏移并统一换算至 UTC；非法日期、越界时间/偏移、缺时区或尾随字符均返回 `-1` 并清空 `out`。

## 5. 平台与后端覆盖

- Windows：`std.datetime` 在 AV、原生 AC PE、真实 `rustc` A2R、真实 Python A2PY 四端同源实跑通过；`std.time.now_rfc3339_utc` 在 AV 实跑通过；与 Python `datetime`/`timedelta`/`fromisoformat` 对拍通过。
- Linux：按 `PLAN-1063` 移交专用 Linux 环境执行，当前记为 `NOT_RUN`。
