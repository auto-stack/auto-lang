---
plan_id: PLAN-1358
status: archived
feature_name: M3 W2 A04b · 基础表达式、数值与文本边界
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-16
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-test-case/language-feature-matrix.md, docs/specs/auto-test-case/feature-organized-corpus.md]
new_spec_components: []
touched_goals: [GOAL-003]
affects: [auto-test-case, auto-av, auto-ac, auto-a2r, ace-migration]
current_step: 7
total_steps: 7
---

# [PLAN-1358] M3 W2 A04b · 基础表达式、数值与文本边界

## 0. 变更摘要

将 W1 发现的基础语义缺口落到同源公共用例。优先覆盖词法、求值顺序、整数各位宽、浮点转换、Unicode 与空串。对仅从返回值无法判断的性质，使用对应后端的独立观测。当前只做计划。

## 1. 目标

证明相同 Auto 程序在 AV、直接 AC、A2R 遵守已发布的运算、控制流和文本合同。需区分相同最终值背后的重复求值、溢出回绕、丢失负零、按字节计字符和 NUL 截断。不得以某个后端的结果充当其他端的预期。

## 2. 架构方案

沿用 [公共语料](../../crates/auto-lang/test/cases/language.suite.ad) 的单一作者。普通程序显式返回可比较的小整数，使用输出或观测计数记录顺序。非法近邻保留原样输入及明确阶段。原始位型、异常原因或资源行为不能由公共接口表达时，补相应职责组命名测试，仍从同一语言输入进入。不得新增语言表面或用调试输出修改产品行为。

## 3. 技术栈

Auto、AutoDown、Checked HIR、Typed MIR、AV、原生 Windows PE、A2R 生成工程与 rustc。Windows x64 MSVC，使用既有测试适配器和固定组。

## 4. 需求分析与背景调查

- 依据[第二波](../design/strategy/v06-m3-delivery-roadmap.md#wave-2)、[W2 分工](../design/strategy/v06-m3-wave2.md#language)、[Design 78 §8](../design/78-v06-aace-and-product-architecture.md#m3-wave2)、[全局总览](../specs/overview.md)及[矩阵](../specs/auto-test-case/language-feature-matrix.md) LFM-01～05、11。数值以[已交付合同](../specs/ace-migration/m2-numbers.md)为准，文本与错误参照 [AV 语言规范](../specs/auto-av/language-parity.md)、[直接 AC](../specs/auto-ac/language-native-lane.md)和 [A2R](../specs/auto-a2r/ordinary-language-and-stdlib.md)。
- 起草基线 `d1429da09b`。[1079 语言测试](../../crates/av/tests/cases/plan1079_language_semantics.rs)已有 NaN、负零、舍入和 NUL 观测，[原生数值测试](../../crates/native/tests/cases/numeric_codegen_tier.rs)与 [A2X 真链测试](../../crates/a2x-worker/tests/cases/numeric_semantics.rs)有各自样本。现役公共 `03_numbers`、`04_text` 的命名用例、Rust 专项和产品支持范围需分开核对，避免重复添加已有覆盖。
- 本轮已授权设计、拆分和立项。执行前接收 [1354](1354-m3-public-case-and-array-oracles.md) 的 23 项补检查结果和新基线。可先只读选例。与 [1359](1359-m3-array-slice-and-store-parity.md) 串行提交 suite 与矩阵。作用域系统、泛型、复杂调用和闭包交 A06，数组交 A04c，移动与捕获交 A05。仅修改 auto-lang 内受影响的用例、必要实现及文档。

## 5. 详细设计

### 5.1 先定位缺口

以 `crates/auto-lang/test/cases/language/` 为根。对照 1354 已交的循环、基本语法和陷阱行，按规范条款列出已有充分、仅见专项、缺公共例、实现不符和须裁定五类。先复用有独立断言的现有行。补例按目录沿用原 ID 规则和单一主类别。新增文件才修改 suite。

| 主作者位置 | 需覆盖的语义与区别 |
|---|---|
| 01_controls/branches-loops.case.ad、02_basics/expressions.case.ad | 前缀、括号、优先级、短路、分支及循环中的求值次序。用带可观测副作用的表达式核次数，另用同形注释及字符串排除文本改写误伤 |
| 03_numbers/literals-conversions.case.ad、wide-unsigned-conversion.case.ad、overflow-traps.case.ad | 六类整数 i8/u8、i32/u32、i64/u64 及 byte、int、uint 别名。按位宽核上下界、相邻有效值、越界、负除法余数、混宽及显式转换。不能用 Rust 默认字宽解释 |
| 03_numbers 下拟增 float-boundaries.case.ad | f32、f64 各核有符号零、非数、除零和取余差异，核 f64 缩窄及向整数转换。用精确数或位型，禁止宽泛误差带 |
| 04_text/interpolation-unicode.case.ad | 逐项核 Unicode 标量数、UTF-8 字节数、转义、内嵌零、空串、非 BMP 和组合字符。格式化参数须按源序仅执行一次 |

### 5.2 实现与兼容边界

入口从 `crates/core/src/source/` 的词法、解析、resolve 与受检表达式追到各产物。AV、AC 共享降低时以不同目标的实际观测定责，A2R 从受检 HIR 单独核。明确违反既有规则且属于本切片的问题，先固化失败和合法对照，再改最小责任路径，保留原能力、错误码及位置。若需新语义、公开接口、布局或跨仓改造，先按 §10 分流。仅适用于 FFI 的宽度不自动进入普通算术。历史脚本尾值与入口歧义不作新推断。

矩阵只更新已验条款。落主后回填 A04b 和 A06/A09 接收项，不改其他波次状态。

### 规范增量

| ID | 类型与路径 | 前后及理由 | 验收 |
|---|---|---|---|
| SD-01 | modify `docs/specs/auto-test-case/feature-organized-corpus.md` | 从各端分散样本增加公共控制、数值和文本对照，说明值与位型各自的证据边界 | AC-01～03 |
| SD-02 | modify `docs/specs/auto-test-case/language-feature-matrix.md` | 在 LFM-01～05、11 标出适用入口、原例和补例、已验证边界及具名剩余项 | AC-04 |

## 6. 测试设计

以下均未执行。在专树根使用 PowerShell，先登记材料目录和 owner。准备清单留在本树默认 target，输出路径每轮新建。逐命令核真实退出码，不跨树借用准备结果。

```powershell
$P = 'D:/autostack/plan-artifacts/plan-1358'
$env:AUTO_PLAN_ARTIFACTS = $P
$env:AUTO_LANG_ROOT = (Get-Location).Path
$suite = 'crates/auto-lang/test/cases/language.suite.ad'
$groups = @('case-av-language-parity','case-ac-language-parity','case-a2r-language-parity')
cargo t @groups --discover-only --out "$P/discovery"
cargo t @groups --prepare-only --timings
& ./target/debug/auto-case.exe identity-inventory --suite $suite
cargo t @groups --out "$P/run"
```

修改前后各取一次清单，使用本树准备的 auto-case。按 [固定组](../../scripts/test-groups.toml)及 [case_inventory / run_case](../../scripts/fixed-tests.py)，在材料目录以短脚本复算每个视图的 `(suite, case, check)` 集合、recipe、source_sha256 和 oracle_sha256，逐项对照 results.json 和各组 report.json 的实际身份。删除一条、复制一条、调换预期摘要、把 SKIP 当通过的副本均须被识别。原件留存到复审。启用项各有唯一真实终态，跳过、未选、首败与重放分列。核实际 AV 执行、AC 原生产物和 A2R 的 rustc 构建与运行，拒绝例核阶段、原因和位置。W1 的 fixed_cost.py 计时汇总曾报错，实跑直接取报告和整命令耗时。

work 做定向反例和受影响完整组，review 独立核查，merge 核冻结提交的组并集。身份和输入未变可复用有效证据。出现 W1 已知失败，保留原断言和组失败，按同版原例复现、核归属及是否新增回归，缺证或本项未过不得签收。Windows 排除 Linux/WSL，专用 Linux 另验。正式性能档单列，批量回归按[最近收据](.last-batch-regression.json)核触发条件。

按修改选择 Rust 组。前端核 `ace-source`，语法或语义模块再加 `ace-syntax`、`ace-semantics`。共享降低改动须加 `ace-lowering ace-av ace-native ace-a2x`，单端补测只取实际职责组和必要消费者。按 `cargo t <组名...> --prepare-only` 后 `cargo t <组名...> --out "$P/rust"` 执行。若完整组仍会写死历史目录，先接 1359 的隔离阶段提交再跑该组，不在本树复制修改或清除其他计划目录。

| ID | 有区分力的正反例与观察 |
|---|---|
| V-01 | `1 + 2 * 3` 与显式括号分别得 7、9。左右两个实参各输出一个标记，核顺序和次数。短路右项为零次，切换左值后恰一次。换行、未闭合与无效基数字面量须在对应阶段失败 |
| V-02 | 每一整数宽度都查最大值加一和相邻合法运算，最小值减一或无符号 0 减一。取运行期实参和超宽字面量分别验 trap 与 source.literal-range。核 `-7/3` 得 -2、`-7%3` 得 -1，MIN 除或余 -1 区分溢出，混宽未转拒绝、显式转换在可表示范围内成功。保留超过 2^53 的整数精确比较 |
| V-03 | `x % ±0.0` 产生自不等且无序的 NaN，`x / ±0.0` 触发除零。NaN 转整拒绝，-0.9 向零得 0。沿用 `float_narrow_rounds_to_even`，1+2⁻²⁴ 缩窄得 1，1+2⁻²³ 精确保留。按 `negative_zero_bits_survive_arithmetic_and_narrowing` 验符号位，单测 +0 与 -0 相等不能证明负零保留。未取得某端位型时不得声称该端位型已验 |
| V-04 | `A中😀\0` 为 4 个标量、9 个字节，再在零后追加 ASCII 检查未截断。空串两种长度均 0。预组合 é 与 e 加组合重音分别 1、2 个标量，禁止把字形数充当字符数。核格式参数输出次序与原始字节 |
| V-05 | 复核三组报告。正常返回 70 不能表明发生异常。沿用 [原生陷阱判定](../../crates/auto-test-cases/src/ac_mn.rs)和已有 [AV 数值测试](../../crates/av/tests/cases/av_numeric_semantics.rs)，仅在实际通道可观察时声明原因。A2R 核正常运行与具名异常输出，rustc 失败不能作语言拒绝 |

## 7. 验收标准

- AC-01（work，V-01）求值次数、顺序与作用分支可重现，非法邻例未误放行。
- AC-02（work，V-02、03）每种承诺位宽与浮点边界有适用端的独立证据，精度、异常和未观测面分列。
- AC-03（work，V-04）字符、字节、空串和格式化断言独立成立，包含 NUL 后的有效数据。
- AC-04（work，V-05）三端按原提交逐项核验，补例可发现，无不明差异。实现修复必须有修前反例、相邻合法控制和修后实测。
- AC-05（review）独立检查 V-01～05、适用边界、旧预期不弱化、编译警告、格式和无调试残留。
- AC-06（merge）冻结组有效，SD-01/02 与落地一致，回读、归档及清理完成。

## 8. 执行步骤

确认执行后按仓规建组 `D:/autostack/.wt/lang-1358/auto-lang`、分支 `plan-1358-dev`，配套 auto-down，禁止链接。主检出只做计划簿记。任务登记沿用以下 ID，逐项完成后在 §9 记证据。

- [✅] T-01（owner_stage work，接 1354）按 §5.1 核原作者文件和三端清单，标明独立断言与缺口，交 V-05、AC-04。
- [✅] T-02（owner_stage work，接 T-01）补 01、02 的词法、短路与求值对照，交 V-01、AC-01。
- [✅] T-03（owner_stage work，接 T-01）补 03 的各宽度、负数、转换与浮点近邻，核 1079、numeric_codegen_tier、numeric_semantics，交 V-02、03、AC-02。
- [✅] T-04（owner_stage work，接 T-01）在 04 补文本及插值对照，核 Unicode 和原始字节，交 V-04、AC-03。
- [✅] T-05（owner_stage work，接 T-02～04）按 §5.2 定责和修复，重放首败，核三组和受影响模块，拟定 SD-01/02，交 V-05、AC-04。
- [✅] T-06（owner_stage review，接 T-05）按 AC-05 独立复核释义、实跑和遗漏，运行 `git diff --check`，核改动区格式。
- [✅] T-07（owner_stage merge，接 T-06 通过）按 AC-06 核冻结提交、落主、规范、路线和批量触发，归档至 `docs/plans/archive/`。核全部输出，清理材料与登记，逐树 wt-guard.ps1 确认 clean 后移除专树及分支。

## 9. 复审记录

- **2026-12-16 · stage: new · PLAN-1358 r1 · outcome: pass**：完成立项与静态核查。
- **2026-12-16 · stage: work + review · delivery_commit: `a46611a9b243cc792ef5a93433c5ef6e134104e` · outcome: pass**：
  - **语料补齐（`745 -> 764` Cases，声明 `2859 -> 2916`，`+57` RUN checks，`language.suite.ad` 新增 `03_numbers/float-boundaries.case.ad`）**：
    - `01_controls/branches-loops.case.ad`：`085-short-circuit-rhs-count`
    - `02_basics/expressions.case.ad`：`120-precedence-grouping-and-comments`、`130-eval-order-binary-and-args`、`140-radix-fraction-rejected`
    - `03_numbers/literals-conversions.case.ad`：`060-all-int-widths-bounds-and-aliases`、`070-mixed-width-rejected`（`resolve/source.type-mismatch`）、`080-literal-range-rejected`（`parse/source.literal-range`）
    - `03_numbers/overflow-traps.case.ad`：`200-i8-max-plus-one-trap`、`210-u8-zero-minus-one-trap`、`220-u32-zero-minus-one-trap`、`230-i64-max-plus-one-trap`、`240-i32-min-div-neg-one-trap`、`250-i64-min-rem-neg-one-trap`
    - `03_numbers/float-boundaries.case.ad`：`010-float-nan-signed-zero-and-trunc`、`020-f64-div-zero-trap`、`030-f32-div-neg-zero-trap`、`040-nan-to-int-trap`（`av.trap.float-to-int` / `70` / `trap:InvalidScalar`）、`050-f64-narrow-overflow-trap`（`av.trap.float-overflow` / `70` / `trap:Overflow`）
    - `04_text/interpolation-unicode.case.ad`：`050-empty-nul-post-data-and-combining`
  - **首败定位与原生修复**：`f64 -> f32` 缩窄溢出（`1e39_d.as(f32)`）在 `closures_lower.rs` / `collections_lower.rs` 缺少溢出守卫且 `lower.rs` 守卫条件反转导致 `exit=0` 静默返回；统一抽提共享 `crate::lower::guarded_fdemote` 并在 `crates/native/tests/cases/numeric_codegen_tier.rs` 增补 `f64-narrow-f32-overflow-trap` 与 `f64-narrow-f32-in-range` 回归控制。`SD-01`（`feature-organized-corpus.md`）与 `SD-02`（`language-feature-matrix.md`）随同分支落地。
  - **独立验证与实测汇总**：
    - `cargo t case-av-language-parity case-ac-language-parity case-a2r-language-parity --out "$P/run-after"`（driver `544.536s`）：`av` `259.48s`（`692 PASS`，另含 4 项已知 Wave 1 Windows `py.*.torch-*` 冷超时）；`ac-direct`（`581 PASS`）；`a2r` `101.14s`（`611 PASS`，另含 1 项已知 Wave 1 失败 `av.parity.1090.owned-capture` -> `PLAN-1361`）。
    - 最终提交前复跑 `cargo t case-ac-language-parity --out "$P/run-after-ac-final"`：准备 `24.865s` + driver `213.862s`，exit `0`，`581/581 PASS`。
    - `cargo test -p ace-av --test conformance plan1079_language_semantics`（`7 passed; 0 failed`）与 `av_numeric_semantics`（`9 passed; 0 failed`，含位型与舍入边界）。
    - 终检（修整 `lower.rs` 中 `list_drop_symbol` 文档注释顺序后）：`git diff --check`（exit `0`）、`cargo check -p ace-native --lib --message-format=short`（exit `0`，`0` 新告警）、`cargo test -p ace-native --test conformance numeric_codegen_tier`（`4 passed; 0 failed`，`7.37s`）。
    - 清单与负控校验 `verify_v01_v05.py`：`inventory-before.json`（SHA-256 `6F8CD723EA7EF4F66741DD6302C4D97CAA93083A3AC177990E1E879A95E6CB27`）→ `inventory-after.json`（SHA-256 `952FE3865188E1257F235A5C2CE835AAEAA1034DBEB26D0D9D446852C723C01C`），`av 677->696`、`ac-direct 562->581`、`a2r 593->612`、`a2py 652->652`，`57/57` 新 RUN 检查 PASS，`5/5` 负控捕获。
- **2026-12-16 · stage: merge · outcome: pass**：`plan-1358-dev`（`a46611a9b2`）ff-merge 落入 `master`；`1358` 非 10 的倍数，不触发批量 `cargo t all`。`D:/autostack/plan-artifacts/plan-1358`（`8768` 文件，`1,082,687,722` 字节）于收尾全删，无遗留持有；`lang-1358` 组工作树及 `plan-1358-dev` 分支经 `wt-guard.ps1` clean 校验后移除。

## 10. 待澄清事项

既有合同内无需新裁定。若目标端未承诺相应表示或行为，先由该端维护者给出边界及样例，涉及新增语言承诺时由用户裁定。不得通过选择较宽容的行为关闭缺口。
