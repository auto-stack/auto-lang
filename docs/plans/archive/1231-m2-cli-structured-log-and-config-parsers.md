---
plan_id: PLAN-1231
status: archived               # drafting → executing → execution_done → reviewed → archived
plan_revision: 1
feature_name: m2-cli-structured-log-and-config-parsers
author: []
created_at: 2026-12-04
updated_at: 2026-12-04
design:
  - docs/design/72-ace-modular-stdlib-evolution.md
specs:
  - docs/specs/stdlib/design/ace-cli-log-config.md
supersedes_spec_components: []
new_spec_components:
  - stdlib/asm/cli
  - stdlib/asm/log
  - stdlib/asm/config
touched_goals:
  - ace-m2-stdlib-wave3
  - ace-m2-cli-log-config
affects:
  - docs/specs/stdlib/design/ace-cli-log-config.md
current_step: 7
total_steps: 7
---

# [PLAN-1231] M2 `std.cli`、结构化日志与 `.env`/TOML-lite 配置解析（Wave 3-A）

## 0. 变更摘要

围绕 [Design 72 §4 Wave 3](../design/72-ace-modular-stdlib-evolution.md#4-四波演进路线wave-1--wave-4共-11-项计划) 的脚本与 CLI 生态缺口（G5），在 L2/L3 纯 Auto 装配面（`stdlib/ace/asm/`）新增三块零 OS 依赖的标准库积木：`std.cli`（POSIX/GNU 风格参数与子命令解析）、`std.log`（分级结构化字段日志，支持 logfmt / JSON 与 `std.streamio.BufWriter` 输出）与 `std.config`（`.env` 与 TOML-lite 内存配置解析器），全量兼容 `AV`、`AC` 独立 PE 与 `A2R` 三端，且不引入任何 `sys.*` 反向依赖。

## 1. 目标

1. 交付 `stdlib/ace/asm/cli.at`（`std.cli`），支持短/长选项、短选项聚合（`-abc`）、`--opt=val` / `--opt val` / `-oval`、`--` 选项终止符、负数字面位置参数、子命令分发、帮助文本生成与确定性错误码。
2. 交付 `stdlib/ace/asm/log.at`（`std.log`），支持 `TRACE..OFF` 分级过滤、结构化键值字段（`Str`/`int`/`bool`）、logfmt 与 JSON 转义格式化，以及向 `std.streamio` `BufWriter` / `List<int>` 的可组合写入。
3. 交付 `stdlib/ace/asm/config.at`（`std.config`），纯内存解析 `.env` 与 TOML-lite 文本并返回带 1-based 错误行号的确定性结果与统一键值查询接口。
4. 在 `AV`、`AC`（独立 PE + `audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`）与 `A2R`（`rustc --edition 2021`）三端跑通验证，保持裸机零 `sys.*` 依赖。

## 2. 架构方案

- **分层定位**：L2/L3 纯 Auto 积木（`stdlib/ace/asm/`），仅注册于 `stdlib_assembled_files`（`experimental/ace/crates/core/src/source/packages/stdlib.rs`）与 `uses_any_asm`（`experimental/ace/crates/source-query/src/modules/packages.rs`），**严禁**注册到 `uses_any_sys`。
- **零碰撞命名**：现有 `stdlib/ace/asm/` 已有 `algo`/`bytes`/`cancel`/`collections`/`conv`/`crypto`/`csvstream`/`datetime`/`digest`/`digest_io`/`ffi_frame`/`gzip`/`hash`/`jsonstream`/`list`/`map`/`map_str`/`math`/`memstorage`/`regex`/`streamio`/`sync`/`text`/`unicode`/`url`，新建 `cli.at`、`log.at`、`config.at` 零冲突。
- **L4 场景装配适配**：`profile: bare-metal` 可单独使用 `std.cli` / `std.config` 解析静态配置或命令帧；`profile: cli-tool` 与 `profile: net-service` 可组合 `std.process.args()` / `std.file.read_text()` / `std.streamio.BufWriter` 构建完整 CLI 与日志管线。

## 3. 技术栈与分层边界

- **实现语言**：ACE 纯 Auto（纯 `i32` 算术、UTF-8 字节扫描；避免 `else if`、`take`/`tag`/`ext` 变量名、`xs[i]` 下标读写、结构体尾逗号及 `List<int>` 参数移动后的 `mir.use-after-move`）。
- **依赖边界**：`std.cli` 仅可依赖 `std.conv`/`std.bytes`；`std.log` 可依赖 `std.conv`/`std.streamio`/`std.memstorage`；`std.config` 可依赖 `std.conv`/`std.bytes`。三者均**禁止**导入 `std.sys*`、`std.file`、`std.env`、`std.process` 或 `std.http*`。

## 4. 需求分析与背景调查

- **来源与依据**：[Design 72 §2 G5 / §3 L3 / §4 Wave 3](../design/72-ace-modular-stdlib-evolution.md)、[Roadmap §43](../design/strategy/ace-m2-delivery-roadmap.md#43-字节流交付后的标准库扩充2026-12-02)。
- **已观察基线**：
  - `stdlib/ace/sys/process.at` 已提供 `args() List<Str>`（含 `process.at:72` 记录的 `List<Str>` 元素只读方法限制注记）与 `env.at` 环境变量读取，但缺乏通用 CLI 参数解析器。
  - `stdlib/ace/asm/streamio.at`（PLAN-1220）已交付 `BufWriter` / `ByteWriter` 写缓冲链，尚无结构化日志前端。
  - `stdlib/ace/asm/jsonstream.at` / `csvstream.at` 已覆盖 JSON/CSV 流式解析，但脚本与服务配置常用的 `.env` 与 TOML-lite 仍为空白。
- **授权与并发边界**：当前仅执行 `drafting` 建档；后续执行必须在独立 worktree `D:/autostack/.wt/lang-1231/auto-lang`（分支 `plan-1231-dev`）进行，暂存证据放 `D:/autostack/plan-artifacts/plan-1231/`。

## 5. 详细设计

### 5.1 `std.cli`（`stdlib/ace/asm/cli.at`）

1. **错误码与规范构建**：
   - `CLI_OK()=0`、`CLI_ERR_INVALID_ARG()=-1`、`CLI_ERR_UNKNOWN_FLAG()=-2`、`CLI_ERR_MISSING_VALUE()=-3`、`CLI_ERR_DUPLICATE_OPT()=-4`。
   - `cli_spec_new(prog_name Str) List<int>`
   - `cli_spec_add_flag(spec, short_cp int, long_name Str, help Str) int`
   - `cli_spec_add_opt(spec, short_cp int, long_name Str, default_val Str, help Str) int`
   - `cli_spec_add_subcmd(spec, name Str, help Str) int`
2. **解析与双通道输入**：
   - `cli_parse(spec, argv List<Str>) List<int>`：兼容 `process.args()` 直接传入；若 AC PE / ACE 面对 `List<Str>` 元素逐字符遍历存在已知限制，内部/辅助同时提供 `cli_argv_new()` + `cli_argv_push(buf, arg Str)` + `cli_parse_buf(spec, argv_buf)`，确保三端均有无障碍路径。
   - 规则：支持 `-v`、聚合短标记 `-abc`（除末尾外必须均为 flag；末尾若为 opt 可紧接值或取下一参数）、`--verbose`、`--out=val`、`--out val`、`--` 之后全部视为位置参数；`-123` 等负数字面当短标记未注册时保留为位置参数；识别首个匹配的子命令名。
3. **查询与帮助输出**：
   - `cli_ok(res) bool`、`cli_err_code(res) int`、`cli_err_msg(res) Str`
   - `cli_has_flag(res, long_name Str) bool`、`cli_flag_count(res, long_name Str) int`
   - `cli_get_opt(res, long_name Str) Str`、`cli_subcmd(res) Str`
   - `cli_pos_count(res) int`、`cli_pos_get(res, idx int) Str`、`cli_usage(spec) Str`

### 5.2 `std.log`（`stdlib/ace/asm/log.at`）

1. **级别与格式常量**：
   - `LOG_TRACE()=10`、`LOG_DEBUG()=20`、`LOG_INFO()=30`、`LOG_WARN()=40`、`LOG_ERROR()=50`、`LOG_OFF()=60`
   - `LOG_FMT_LOGFMT()=0`、`LOG_FMT_JSON()=1`
2. **记录构建与格式化**：
   - `log_new(min_level int, fmt int)`、`log_set_level(lg, level int)`、`log_set_format(lg, fmt int)`、`log_enabled(lg, level int) bool`
   - `log_rec_new(level int, msg Str)`、`log_rec_str(rec, key Str, val Str)`、`log_rec_int(rec, key Str, val int)`、`log_rec_bool(rec, key Str, val bool)`
   - `log_format_line(lg, rec) Str`：低于 `min_level` 返回 `""`；logfmt 转义空白/引号/反斜杠/换行；JSON 输出合法单行 JSON 对象并转义 `"`/`\`/`\n`/`\r`/`\t`。
3. **字节与 `std.streamio` 写入桥接**：
   - `log_emit_bytes(lg, rec, out List<int>) int`：追加一行（含 `\n`）到 `out`，被级别过滤时返回 `0` 且不写字节。
   - `log_emit_writer(lg, rec, bw List<int>, dst_store List<int>) int`：直接写入 `std.streamio.BufWriter`。

### 5.3 `std.config`（`stdlib/ace/asm/config.at`）

1. **`.env` 解析**：
   - `dotenv_parse(src Str)`：支持 `export KEY=VAL`、空行、`#` 注释、单引号字面值、双引号转义（`\n`/`\r`/`\t`/`\"`/`\\`）、非引号值尾随 `#` 注释与首尾裁剪、同名后覆盖；未闭合引号或缺少 `=` 的非法行记录 `1-based` 错误行号与负错误码。
2. **TOML-lite 解析**：
   - `toml_parse(src Str)`：支持 `[section]` 与 `[a.b]` 表头、点分键 `a.b = val`、基础/字面字符串、带 `_` 分隔的符号整数、`true`/`false` 布尔值、单行扁平数组 `[1, 2, 3]` / `["a", "b"]`、`#` 行内注释；非法表头/重复非法键/语法错误记录 `1-based` 错误行号。
3. **统一查询契约**：
   - `cfg_ok(c) bool`、`cfg_err_code(c) int`、`cfg_err_line(c) int`、`cfg_key_count(c) int`
   - `cfg_has(c, key Str) bool`、`cfg_get_str(c, key Str, def Str) Str`、`cfg_get_int(c, key Str, def int) int`、`cfg_get_bool(c, key Str, def bool) bool`
   - `cfg_array_len(c, key Str) int`、`cfg_array_get_str(c, key Str, idx int) Str`、`cfg_array_get_int(c, key Str, idx int) int`

### 规范增量

| ID | 路径 | 变更前 | 变更后 | 关联 AC |
|---|---|---|---|---|
| `SD-1231-01` | `stdlib/ace/asm/cli.at` | 仅 `std.process.args()` 返回原始字符串列表，无参数解析器 | 新增纯 Auto POSIX/GNU 参数与子命令解析器 `std.cli` | `AC-1`, `AC-4` |
| `SD-1231-02` | `stdlib/ace/asm/log.at` | 无统一分级结构化日志积木 | 新增支持 logfmt/JSON 与 `std.streamio.BufWriter` 桥接的 `std.log` | `AC-2`, `AC-4` |
| `SD-1231-03` | `stdlib/ace/asm/config.at` | 无 `.env` 与 TOML-lite 内存解析器 | 新增带 1-based 行号诊断与统一查询接口的 `std.config` | `AC-3`, `AC-4` |

*状态同步（merge 时执行）*：更新 [Design 72 §4](../design/72-ace-modular-stdlib-evolution.md) 与 [Roadmap §43](../design/strategy/ace-m2-delivery-roadmap.md) 为 `archived`。

## 6. 测试设计

测试文件：`experimental/ace/crates/av/tests/cases/cli_log_config_1231.rs`（注册于 `conformance.rs`，每个 `#[test]` Debug 运行 `<= 10.000s`）：
- **V-01（`std.cli` 正反控）**：覆盖短/长选项、`-abc` 聚合、`--opt=val`、`-oval`、`--` 分隔符、负数字面位置参数、子命令与 `cli_usage`；负控覆盖未知选项（`CLI_ERR_UNKNOWN_FLAG`）、缺失选项值（`CLI_ERR_MISSING_VALUE`）。
- **V-02（`std.log` 与 `std.config` 正反控）**：覆盖 `std.log` 级别阈值屏蔽、logfmt/JSON 转义与 `BufWriter` 写入；覆盖 `.env`（`export`/引号转义/行内注释/错行负控）与 TOML-lite（表头/点分键/下划线整数/布尔/扁平数组/语法错行负控）。
- **V-03（三端与零 OS 门禁）**：
  - `AV`、`AC`（`build_collections_checked` + `audit_ordinary_pe_imports` 零 `ws2_32.dll`/`advapi32.dll`）与 `A2R`（`rustc --edition 2021`）同源实跑一致，且默认装配不包含任何 `sys.*` 模块；
  - 执行命令：`cargo test --manifest-path experimental/ace/Cargo.toml -p ace-av --test conformance --features test-toolchain cli_log_config_1231 -- --test-threads=1 --nocapture` -> **5/5 PASS**（`v01_cli_ac_pe` `1.622s`, `v01_cli_av` `0.456s`, `v02_log_and_config_ac_pe` `2.676s`, `v02_log_and_config_av` `1.139s`, `v03_zero_os_and_a2r_parity` `3.991s`）；
  - `cargo test --manifest-path experimental/ace/Cargo.toml -p ace-core stdlib::tests -- --nocapture` -> **4/4 PASS**（`0.40s`）；
  - `cargo t ace-stdlib ace-a2x` -> `ace-stdlib` **2/2 PASS**、`ace-a2x` **443/443 PASS**。

## 7. 验收标准

- `AC-1`: `std.cli` 全部正反控通过且与 `process.args()` / 缓冲区入口兼容。
- `AC-2`: `std.log` 分级过滤、logfmt/JSON 转义与 `std.streamio.BufWriter` 集成通过。
- `AC-3`: `std.config` `.env` 与 TOML-lite 全部语义与 1-based 行号负控通过。
- `AC-4`: `AV` / `AC PE` / `A2R` 三端一致，保持零 `sys.*` 反向依赖、零新增编译告警。

## 8. 执行步骤

- [x] `T-01`: (`work`) 创建 `D:/autostack/.wt/lang-1231/auto-lang`（`plan-1231-dev`）及 `D:/autostack/plan-artifacts/plan-1231/`，核对 `std.streamio` / `std.conv` / `std.bytes` 签名。
- [x] `T-02`: (`work`) 实现 `stdlib/ace/asm/cli.at`（`std.cli`）。
- [x] `T-03`: (`work`) 实现 `stdlib/ace/asm/log.at`（`std.log`）。
- [x] `T-04`: (`work`) 实现 `stdlib/ace/asm/config.at`（`std.config`）并注册三模块到 `stdlib.rs` 与 `source-query/.../packages.rs`（仅 `uses_any_asm`）。
- [x] `T-05`: (`work`) 编写并跑通 `cli_log_config_1231.rs`（`AV` / `AC PE` / `A2R` 三端与零 OS 门禁，单用例 `<= 10.000s`）。
- [x] `T-06`: (`work`) 跑通回归 `cargo t ace-stdlib ace-a2x` 与 `ace-core stdlib::tests`。
- [x] `T-07`: (`review` / `merge`) 沉淀规范至 `docs/specs/stdlib/design/ace-cli-log-config.md`，完成独立复审、`--ff-only` 落主、归档与 worktree 清理。

## 9. 复审记录

- `stage: new` | `plan_id: PLAN-1231` | `plan_revision: 1` | `outcome: pass` | `next: work (awaiting user confirmation)`
- 基线快照：`master@52c35162de`，模块命名经核对无 `asm/` 或 `sys/` 冲突。
- `stage: review+merge` | `outcome: pass` | 代码落主提交 `01090f812d`（`--ff-only`）。
- 规范沉淀：`docs/specs/stdlib/design/ace-cli-log-config.md`（SHA256 `D636218DE93B395265586C2AF9D0CCA9C279703FD242EB26F39CFA2D01031782`）。
- 独立复审结论：`AC-1`..`AC-4` 全部满足，零 `sys.*` 依赖、零新增编译告警、无 workaround；worktree `lang-1231` 经 `wt-guard.ps1` 验证 `clean` 后移除，`plan-artifacts/plan-1231` 已清理。

## 10. 待澄清事项与 Re-plan 条件

- **Re-plan if**：
  1. `List<Str>` 元素索引/借用在 `AC PE` 面临与 `process.at:72` 相同的只读限制且无法在 `cli_parse` 中安全桥接，需裁定是否仅暴露 `cli_parse_buf` 入口。
  2. `std.log` 需要引入超出 `std.conv` / `std.streamio` 的依赖（例如格式化时间依赖 `sys.time`）导致破坏纯 `asm` 零 OS 边界。
