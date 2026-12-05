# ACE 结构化错误链与测试/基准框架规范（PLAN-1237）

> 路径：共享纯 Auto `stdlib/ace/asm/{error,testing}.at`（零 OS 导入）
> 状态：active（PLAN-1237 交付）

## 1. `std.error`（`stdlib/ace/asm/error.at`）

- **统一错误类别**：`ERR_KIND_{OK,INVALID_ARG,NOT_FOUND,OUT_OF_BOUNDS,TIMEOUT,CANCELLED,IO,AUTH,OVERFLOW,STATE,PROTOCOL,INTERNAL}`。
- **因果链存储**：`err_chain_new()`、`err_root(st, kind, code, domain, msg)`、`err_wrap(st, cause_id, kind, code, domain, msg)`、`err_kind`/`err_code`/`err_cause`/`err_domain`/`err_msg`/`err_depth`。
- **匹配与格式化**：`err_is_kind`/`err_is_code`（沿因果链追溯）、`err_format_chain`（输出 `[domain#code] msg -> caused by: ...`）。

## 2. `std.testing`（`stdlib/ace/asm/testing.at`）

- **套件与结构化 diff 断言**：`suite_new`/`suite_case_begin`/`suite_case_end`/`suite_skip`/`suite_is_ok`、`assert_true`/`assert_false`/`assert_eq_i32`/`assert_ne_i32`/`assert_eq_str`/`assert_contains_str`/`assert_near_f64`/`assert_eq_bytes`（逐字节定位首个差异下标）。
- **报告输出**：`suite_report`（人类可读失败明细）与 `suite_report_json`。
- **零 OS 基准统计与模糊生成**：`bench_stats_new`/`bench_record`/`bench_{count,min,max,mean,p50,p95,format_summary}`；`fuzz_gen_i32`/`fuzz_gen_ascii_str`/`fuzz_gen_bytes`/`fuzz_shrink_i32`（基于 `std.prng` 确定性生成）。

## 3. 验证指针

- `experimental/ace/crates/av/tests/cases/error_testing_1237.rs`
- `cargo t ace-stdlib ace-a2x`
