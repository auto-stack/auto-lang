---
spec_id: ace-cli-log-config
title: ACE 纯 Auto CLI 解析、结构化日志与配置解析（std.cli / std.log / std.config）
status: active
plan: PLAN-1231
updated_at: 2026-12-04
---

# ACE 纯 Auto CLI 解析、结构化日志与配置解析

## 1. 范围与模块分层

- `std.cli`（`stdlib/ace/asm/cli.at`）、`std.log`（`stdlib/ace/asm/log.at`）与 `std.config`（`stdlib/ace/asm/config.at`）均为 L2/L3 纯 Auto 装配模块，仅注册于 `stdlib_assembled_files()` 与 `uses_any_asm`，**零 `sys.*` / OS 反向依赖**。
- 裸机（`profile: bare-metal`）、CLI 工具（`profile: cli-tool`）与网络服务（`profile: net-service`）均可在 `AV`、`AC`（独立 PE）与 `A2R` 三端同源复用。

## 2. `std.cli` 公开合同

- 错误码：`CLI_OK()=0`、`CLI_ERR_INVALID_ARG()=-1`、`CLI_ERR_UNKNOWN_FLAG()=-2`、`CLI_ERR_MISSING_VALUE()=-3`、`CLI_ERR_DUPLICATE_OPT()=-4`。
- 规范构建与帮助：`cli_spec_new(prog_name Str)`、`cli_spec_add_flag(sp, short_cp int, long_name Str, help Str)`、`cli_spec_add_opt(sp, short_cp int, long_name Str, default_val Str, help Str)`、`cli_spec_add_subcmd(sp, name Str, help Str)`、`cli_usage(sp) Str`。
- 输入与解析：
  - `cli_argv_new()` / `cli_argv_push(buf, arg Str)` / `cli_parse_buf(sp, buf)`（无 `List<Str>` 元素视图限制）。
  - `cli_parse(sp, argv List<Str>)`（通过 `argv.remove(0)` 消费 `List<Str>` 并委托 `cli_parse_buf`）。
  - 支持 `-v`、聚合短标记 `-vvf`、`-oval`、`--opt=val`、`--opt val`、`--` 选项终止符、未注册数字负号位置参数（如 `-42`）及子命令分发；拒绝未知标记（`-2`）、缺失值（`-3`）及 `--flag=val`（`-1`）。
- 查询：`cli_ok`、`cli_err_code`、`cli_err_msg`、`cli_has_flag`、`cli_flag_count`、`cli_get_opt`、`cli_subcmd`、`cli_pos_count`、`cli_pos_get`。

## 3. `std.log` 公开合同

- 级别常量：`LOG_TRACE()=10`、`LOG_DEBUG()=20`、`LOG_INFO()=30`、`LOG_WARN()=40`、`LOG_ERROR()=50`、`LOG_OFF()=60`。
- 格式常量：`LOG_FMT_LOGFMT()=0`、`LOG_FMT_JSON()=1`。
- 记录与写入：`log_new`、`log_set_level`、`log_set_format`、`log_enabled`、`log_rec_new`、`log_rec_str`、`log_rec_int`、`log_rec_bool`、`log_format_line`、`log_emit_bytes` 与 `log_emit_writer(lg, rec, bw, w, dst_store, buf_store)`（桥接 `std.streamio.buf_writer_write`）。低于 `min_level` 时返回 `""` / `0` 且不写入任何字节。

## 4. `std.config` 公开合同

- 错误码：`CFG_OK()=0`、`CFG_ERR_SYNTAX()=-1`、`CFG_ERR_UNTERMINATED_QUOTE()=-2`、`CFG_ERR_INVALID_SECTION()=-3`、`CFG_ERR_INVALID_VALUE()=-4`、`CFG_ERR_INVALID_KEY()=-5`，伴随精确 `1-based` `cfg_err_line`。
- 解析器：
  - `dotenv_parse(src Str)`：支持 `export KEY=VAL`、`#` 注释、单/双引号转义、行内 `#` 注释与同名后覆盖。
  - `toml_parse(src Str)`：支持 `[section]` / `[a.b]` 表头、点分键、基础/字面字符串、带 `_` 整数、`true`/`false` 布尔值与单行扁平数组（`Str`/`int`）。
- 统一查询：`cfg_ok`、`cfg_err_code`、`cfg_err_line`、`cfg_key_count`、`cfg_has`、`cfg_get_str`、`cfg_get_int`、`cfg_get_bool`、`cfg_array_len`、`cfg_array_get_str`、`cfg_array_get_int`。

## 5. 三端与零 OS 覆盖

- Windows：`cli_log_config_1231` 5/5 PASS（AV `0.456s`/`1.139s`，AC PE `1.622s`/`2.676s` + `audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`，A2R `rustc --edition 2021` `3.991s` + 默认装配零 `sys.*`）；`ace-stdlib` 2/2、`ace-a2x` 443/443、`ace-core stdlib::tests` 4/4（`0.40s`）全绿。
