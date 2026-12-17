---
plan_id: PLAN-1366
status: archived
feature_name: M3 W3 A07a · 包身份、可见性与跨模块调用
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 1
supersedes_spec_components: []
new_spec_components:
  - SD-01@docs/specs/auto-test-case/language-feature-matrix.md
  - SD-02@docs/specs/auto-av/language-parity.md
touched_goals:
  - M3-W3-A07a
  - D-1347-01
  - D-1347-02
affects: [auto-av, auto-test-case, ace-migration]
current_step: 7
total_steps: 7
---

# [PLAN-1366] M3 W3 A07a · 包身份、可见性与跨模块调用

## 0. 变更摘要

先确认导入和重导出实际指向哪个包、模块和声明，再用同一条路径复核 D-1347-01/02。向全局初始化和 JSON/CSV 交付可以独立复现的工程。

## 1. 目标

同名模块互不覆盖，合法重导出和别名可用，私有声明不可越界。跨模块形参保持元素类型。公开 `JsonEncodable` 经过标准库装配和包绑定后仍能按原合同使用。

## 2. 架构方案

由 `crates/core/src/source/modules/binding.rs::bind_modules` 作有限模块对照。真实包沿 `packages/graph.rs`、`packages/stdlib.rs`、`packages/binding.rs::unit_key` 与 `fn_symbol` 追到受检调用和各后端执行。分别检查独立文件与多文件包入口。

## 3. 技术栈

AutoDown 多文件 Case、Rust、Auto 包绑定、标准库装配、AV / AC / A2R / A2PY。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A07a 分工](../../design/strategy/v06-m3-wave3-language.md#a07a)、[仓库概览](../../specs/overview.md)和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-03、07、16。专项合同见 [language-parity](../../specs/auto-av/language-parity.md)、[feature-organized-corpus](../../specs/auto-test-case/feature-organized-corpus.md)、[m2-stdlib-data](../../specs/ace-migration/m2-stdlib-data.md)、[array-slices](../../specs/auto-semantics/array-slices.md)。

取材于本仓 `fe9e44d049`，已含 A01、A04、A05 和 Q1。`11_modules/imports-globals.case.ad` 有 23 例。`D-1347-01` 同时记录不同元素类型 List 的跨单元暴露与 byte 字面量推导。`D-1347-02` 记录四端 `source.module-private`，但 `stdlib/ace/std/json_auto.at` 已有 `pub spec JsonEncodable`，`AUTO_JSON_NAMES` 及 `Faces::Auto` 的 `Target::Spec` 路径也已存在。1361 记录 A2R 组全过，须查当前原 Case 的独立终态。

**并行与授权**　可立即复核主线。优先交 [PLAN-1367](1367-m3-global-initialization-and-ownership.md) 包图、[PLAN-1368](1368-m3-stdlib-surface-and-json-csv.md) 四端原例与 [PLAN-1364](1364-m3-generic-constraint-composition.md) 异包样本。持有 `packages/binding.rs` 首次写入权，交回时记录提交。只读 23_stdlib，由 1368 写数据例。

本轮授权限 auto-lang 分析及立项。实施前确认计划和采用版本，不改外仓。

## 5. 详细设计

1. 按 `package/module.at`、入口模块、依赖和重导出别名记录实际绑定键。给两个同名模块不同的返回值，交换依赖列序及别名，另设同名私有项。区别导入环和初始化环，后者由 1367 验证。
2. 从两个显式带类型的参数开始，单文件、跨单元、单一暴露和双暴露逐步改变一个因子。另把推断的 int 列表、显式 byte 数据、切片视图及两种数组拼写分开。依据元素合同判定合法项，禁止去掉元素检查或整体隐式转换。
3. 对原 `av.parity.1124.json-csv-packages` 保存完整作者输入与装配来源，沿 `auto_json_source`、导出表、`Target::Spec` 和 schema 合成逐层核。若已恢复，查明版本、路径或工具差异，补最小回归和债务依据。仍失败则只修归属层。以同名用户私有 spec 反证硬编码放行。

**路线交接**　交付可复现包键、清单与各自哈希。`D-1347-01` 的子问题分别记结论，`D-1347-02` 仅在四端原检查逐项取得证据后再关闭，Gen1 的 `module-missing` 交 A09。合入后更新 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a07a) 和总表链接。

### 5.1 在途执行提示（沿用 r1 的 T、V、AC）

先对照本计划 §8、§9 与专树实际输出，已交接的输入可继续使用。以下按根因分工，不改变既有验收条件。§6 的示例演示 AV，**A2PY 使用 `--check a2py`**。四端重放及部分选择的退出码见[执行指南](../../guides/m3-wave3-language-execution.md#case)。

**T-01 · 先交两个能被下游复用的小样本。** 在 `crates/av/tests/cases/module_packages_960.rs` 从 `input`、`four_end_inputs`、`packages_960_isolation_rejections_and_repair` 找多文件输入和修复后重编的写法。第一份给 1364、1367，列出入口、每个虚拟文件的包名、模块名、版本、别名及预期。第二份给 1368，保留 `av.parity.1124.json-csv-packages` 的 `main.at` 与 `model.at`、原 recipe、首条诊断或实跑值。交接可写在 §9，不需要复制整套源码。

**T-02 · 拆开包身份、导入可见性和全局状态。**

1. 从 `11_modules/imports-globals.case.ad` 读 `same-module-name-in-two-packages` 的文件布局。先另建无全局状态的 Rust 测试输入。两个包都提供 `values.answer`，分别返回 4、2，入口用两个不同别名计算 `10 * a() + b()`。声明和依赖原顺序得 42，倒换文件枚举顺序仍得 42，仅交换两个别名绑定得 24。
2. 先保留同名方法与相同调用，再仅将其中一个改成私有，验证直接引用及经 facade 转发的错误。删除真正定义触发 missing，补回后原上下文应恢复。分别核 `source.module-private`、`source.module-missing`、`source.module-cycle`，不要和 1367 的 `source.module-init-cycle` 混淆。
3. 若枚举顺序改变结果，先查 `crates/core/src/source/packages/binding.rs` 的 `unit_key`、`fn_symbol` 与重导出目标。若前端身份正确而只有某一端结果不同，再查该端符号和实际调用。只在单端失败时保留另外几端的有效输出。

**T-03 · D-1347-01 两个现象分开判。** 同一份被调单元逐步扩展，固定返回值与实参内容，只改表内一项。检查调用前的实际元素类型、形参类型和参数位置。

| 对照 | 保持不变 | 改动与结论 |
|---|---|---|
| 单个导出 → 两个导出 | 同一个已成功的 int 调用 | 新增参数类型为 byte 列表、但本次并未调用的函数。若原调用不再链接，优先查导出签名集合和元素类型映射 |
| 单文件 → 跨模块 | 同一对具体函数，先各自单独验证 | 保留实际调用并移动定义位置，再分别用 `[]T`、`List<T>`。仅跨包失败时检查导出与导入后的类型身份 |
| 显式 byte → 推断字面量 | 调用位置和 byte 形参 | 用已核准的显式 byte 输入、未定型字面量、明确错误的 int 列表逐一测试。先记录实际定型，再按 §10 裁定。若首诊只有 `expected list, found list`，同时记录双方元素类型和源码位置 |
| 列表 → 只读切片 | 相同元素及底层数据 | 只在前一行有效类型上增加 Slice 对照。纯列表已能触发的差异保留在包绑定行 |

**T-04 · D-1347-02 先找原始失败层。** 从 `stdlib/ace/std/json_auto.at` 的 `pub spec JsonEncodable`，追到 `crates/core/src/source/packages/stdlib.rs` 的 `auto_json_source` 和 `AUTO_JSON_NAMES`。接着看 `packages/binding.rs` 中 `Faces::Auto` 对 `std::json` 的 `Target::Spec` 分支，最后再看 `json_encode_synth.rs`。单文件嫁接通过并不能证明工程路径通过。

- 原包按 1124 的路径显式导入，读回 `sku-9` 和数量 3，CSV、TSV 的原判据全部保留。AV、AC、A2R、A2PY 分别读报告。A2R/A2PY 的程序值 42 可以由输出承载，按各自原 oracle 判定。
- 用自己的普通包声明同名私有 spec，去掉或加回公开修饰。若只有 std 能通过，核真实来源和可见性。若用户私有声明也能跨包导入，检查是否把特例扩散到了所有同名项。
- 旧债若无法重现，记录原例源码和工具身份、四端逐项结果及近邻负控，不为制造代码变更添加多余特判。若只在 23_stdlib 的数据行为失败，将最小输入交 1368，保留本案的工程回验。

定向先用 `cargo t ace-av --prepare-only` 与 `cargo t ace-av --test-name module_packages_960 --out "$P/packages"`。最终在 §9 按“包键、双暴露、字面量、1124 四端、文件交回”分别写出结论，注明 `packages/binding.rs` 的可接收提交。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-03/16 的包身份、同名私有项与 D-1347-01/02 从历史描述更新为按入口判定的覆盖 | 区分曾经失败与当前合同 | AC-01、AC-02、AC-03 |
| SD-02 | modify | `docs/specs/auto-av/language-parity.md` | PLAN-1085 节补包身份、可见性与双元素类型形参的最小对照 | 确定工程绑定边界 | AC-01、AC-02 |

## 6. 测试设计

以下均为待执行项。先重放原例，再做可区分错误实现的对照。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 1085 `dependency-reexport-alias`、`same-module-name-in-two-packages`。先用不含全局的同名函数，随后复用原有状态例 | 原别名得 42。两个包分别返回 4 和 2，十位组合 42，交换别名变 24，交换输入文件顺序不变。原 AC 跳过独列交 1367 | AC-01 |
| V-02 | 1085 `private-import`、`missing-import`、`cyclic-import`，另试经别名重导出私有项及同名假 spec | 原三例分别 `resolve/source.module-private`、`source.module-missing`、`source.module-cycle`。间接越权也拒绝，不能意外指向 std 或执行入口 | AC-01 |
| V-03 | 用同一被调单元暴露 int 与 byte 两个具体参数函数，分开和同时调用。比较 `[]T` 与原 `List<T>`、显式 byte 与错误元素 | 本来合法的调用在增加无关导出后值与类型保持。跨单元与单元内选择同一形参。错误元素在源侧定位，两个同名 list 的实际元素区别可追查 | AC-02 |
| V-04 | 保留 `1124.json-csv-packages` 的 `model.at` 和 `main.at`，比较普通单文件、原包和只含公开 spec 的最小包 | 四端各验原预期的 42 及对应输出。`Item` 序列化保留 sku-9 与数量 3，带引号 CSV 与 TSV 验证仍经过原包。产物端核真实运行 | AC-03 |
| V-05 | 移除最小包唯一所需的公开导出，另测普通用户私有同名定义和相邻公开类型 | 改动只影响相应声明。非法导入不能因名字相同或全局白名单获得公开权限。保留原源码位置和被拒模块身份 | AC-01、AC-03 |

```powershell
$P = "D:/autostack/plan-artifacts/plan-1366"
$groups = @('case-av-language-parity', 'case-ac-language-parity', 'case-a2r-language-parity', 'case-a2py-language-parity')
cargo t @groups --prepare-only --out "$P/prepare"
if ($LASTEXITCODE -ne 0) { throw "prepare failed" }
pwsh -NoProfile -Command {
    param($root, $caseId, $lane)
    $m = Get-Content -Raw -LiteralPath "$root/prepare/prepared.json" | ConvertFrom-Json -AsHashtable
    $rows = @($m.invocations | Where-Object target -eq $lane)
    if ($rows.Count -ne 1 -or !$rows[0].tool_env.AUTO_FIXED_CASE_PARENT) { throw "missing case entry" }
    $env:AUTO_TEST_DOMAIN = $rows[0].domain
    foreach ($item in $rows[0].tool_env.GetEnumerator()) {
        [Environment]::SetEnvironmentVariable($item.Key, $item.Value, "Process")
    }
    & $env:AUTO_FIXED_CASE_PARENT identity-inventory --suite $rows[0].suite
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & $env:AUTO_FIXED_CASE_PARENT run --suite $rows[0].suite --case $caseId --target $lane --out "$root/seed-$lane-$caseId"
    exit $LASTEXITCODE
} -Args $P,"av.parity.1124.json-csv-packages","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-source ace-semantics ace-av`。动共享降层另验 `ace-lowering ace-native ace-a2x`，装配改动补 `ace-stdlib`。A2PY 仅为四端旧债和实际共享影响附加。具体命令按 [固定组清单](../../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 模块身份和重导出有正反证据，同名、私有、缺失、循环可区分。
- AC-02 · work · 双暴露与字面量定型分别有同源对照和归属，修复承诺内的跨包偏差。
- AC-03 · work · 原 JSON/CSV 工程四端逐行对账，验证私有负控。记录历史差异及交接，不以单文件成功代替工程。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1366/auto-lang`、`plan-1366-dev`，按组补 auto-down。登记 `$P` 的 owner、用途和状态。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。在 `11_modules/imports-globals.case.ad`、`23_stdlib/json-csv.case.ad` 和 `module_packages_960.rs` 重放 V-01/02/04，给 1367/1368 交输入与首败（AC-01、03）。
- [x] T-02 · work · 接 T-01。用 `crates/av/tests/cases/module_packages_960.rs` 和 `packages/binding.rs` 的包测试加入无全局的身份变体，复核 V-01/02/05。交 1364 包键（AC-01）。
- [x] T-03 · work · 接 T-01。提取 D-1347-01 的两类最小包，在 `crates/core/src/source/packages/binding.rs` 及既有包入口测试 V-03，纠正承诺内差异（AC-02）。
- [x] T-04 · work · 接 T-02/03。追 `stdlib.rs` 与 `json_encode_synth.rs`，核 V-04/05 和四端终态，登记两笔债务的分项结论，交回包绑定文件（AC-01、03）。
- [x] T-05 · work · 汇齐 T-01～T-04。按 §6 复验完整职责组和消费者，回填 V 项、首败、重放、采用提交及未验边界，起草 SD 增量，核 AC-01～03。
- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04。
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。

### §7/§8/§9 验证与交接摘要

- **包键与可见性修复（交 PLAN-1364 / 1367）**：`unit_key("one","values") = "one::values"`、`unit_key("two","values") = "two::values"`、`fn_symbol("one","values","val","app::main") = "p3_onem6_values_val"`、`fn_symbol("two","values","val","app::main") = "p3_twom6_values_val"`。修复 [binding.rs](../../../crates/core/src/source/packages/binding.rs)`::public_target` 经别名间接重导出私有声明的归因顺序依赖（`blame_owner`/`blame_span`/`is_reexport` 统一定位于重导出方 `source.module-reexport-private`），并删除原第 2515 行死代码 `Target::Spec` 硬编码旁路。
- **`D-1347-01`（V-03）分项结论**：(a) 被调单元同时暴露 `List<int>`/`List<byte>`、`[]int`/`[]byte` 与 `Slice<int>`/`Slice<byte>` 参数在单调与双调下均正常绑定与执行（`plan1366_d1347_01_repro_dual_int_and_byte_list_exports`）；(b) 复现 `var bs []byte = [1, 2]` 在 `resolve.rs` 非空 `plain_array` 分支忽略 `ann` 导致局部与字面量误标 `List<int>` 并在传参报 `Verify:source.type-mismatch`；修改 `resolve.rs`（`Stmt::Let` `plain_array` / `expr_with_context` / `resolve_array_literal` / `array_push`）尊重显式 `List<T>`/`[]T` 注解且保留无注解 `[1, 2]` 为 `List<int>`，修改 `typecheck.rs::expect_vt`（`describe_vt`）区分元素类型渲染 `expected list<u8>, found list<i32>`，并同步修正 `plan1347_readonly_slices.rs:81`、`plan1347_readonly_slices_runtime.rs:110` 遗留缺 `.to(int)` 的测试返回值。
- **`D-1347-02`（V-04/05）分项结论**：`av.parity.1124.json-csv-packages`（source hash `45f9e8e4edfd`）在四端均已通过（历史根因为 `adca939265` 启用 `d.specs` 可见性时 `stdlib/ace/std/json_auto.at` 暂为私有的 `spec JsonEncodable`，`05755ba025` 已加 `pub`）；本计划移除 `Target::Spec` 旁路并锁定单文件、原包、最小公开包、去 `pub` 与用户私有同名 `spec` 负控，复跑四端 `verify-seed-*` 全 pass（`av` `1477ms`、`ac` `2684ms`、`a2r` `1412ms` 含 `a2x_lang_run.exe`、`a2py` `2106ms`）。
- **冻结测试并集（`D:/autostack/plan-artifacts/plan-1366`，`prepare-final` `2219.95s`、`verify-final` `1219.09s`）**：
  - `ace-source`: PASS `1430/1430` (`1` ignored, prep `2.53s`, run `19.48s`, total `22.08s`)
  - `ace-semantics`: PASS `305/305` (`0` excl, prep `11.39s`, run `14.89s`, total `26.31s`)
  - `ace-av`: batch FAIL `2581/2588` (`1` ignored, prep `8.82s`, run `298.04s`, total `308.65s`; 7 项超时均已打印功能 `PASS`、仅超 `<10s` 并发壁钟；`-j 1` 隔离重放 `9/9` PASS `5.199s`)
  - `ace-stdlib`: PASS `2/2` (`0` excl, prep `1.36s`, run `3.02s`, total `4.39s`)
  - `ace-lowering`: PASS `12/12` (`0` excl, prep `0.93s`, run `1.08s`, total `2.02s`)
  - `ace-native`: PASS `540/540` (`0` excl, prep `18.47s`, run `108.88s`, total `127.40s`)
  - `ace-a2x`: PASS `713/713` (`15` ignored, prep `23.25s`, run `89.22s`, total `114.63s`)
  - `case-av-language-parity` (`suite` `939069704eed636a`): batch `730 PASS / 2 ERROR / 346 SKIP` (`run 169.24s`, `total 180.75s`)；隔离重放两项既有 PyTorch 壁钟用例：`py.slicing.1127.numpy-torch` PASS (`2473ms`)，`py.float-args.1129.torch-lr-computed` 首温超预算后再测 PASS (`2810ms`)
  - `case-ac-language-parity`: PASS (`617 PASS / 346 SKIP`, `run 101.14s`, `total 115.04s`)
  - `case-a2r-language-parity`: PASS (`649 PASS / 346 SKIP`, `run 111.46s`, `total 130.21s`)
  - `case-a2py-language-parity`: PASS (`660 PASS / 2 SKIP`, `run 167.42s`, `total 183.55s`)

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1366 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-17 · stage: review · PLAN-1366 · outcome: pass · next: merge。独立核对 `plan-1366-dev` 6 个改动文件：未修改 `23_stdlib/`，无新增编译告警或旁路；V-01..V-05 均具正反实证；`SD-01`（[language-feature-matrix.md](../../specs/auto-test-case/language-feature-matrix.md)）、`SD-02`（[language-parity.md](../../specs/auto-av/language-parity.md)）及 [KNOWN-DEBT-AND-RISKS.md](../KNOWN-DEBT-AND-RISKS.md)（`D-1347-01`/`D-1347-02` CLOSED）已逐项对齐。7 项 `ace-av` `<10s` 壁钟失败与 2 项 AV PyTorch 准备壁钟错误均已具名隔离重放通过，未作隐蔽豁免。

2026-12-17 · stage: merge · PLAN-1366 · outcome: merged & archived。代码提交 `52bf4d40bf12af711a716c8de16f217aecb407a7`，合入提交 `13806d3e0fa3bdc45755bd5b75526047c0648ed5`。收尾路径对账：除专属工作树 `D:/autostack/.wt/lang-1366/{auto-lang,auto-down}`（`wt-guard.ps1` `clean` 后删除）及唯一暂存区 `D:/autostack/plan-artifacts/plan-1366`（共 `11457` 个文件 / `1794531383` 字节，已整体删除并刷新 `.retention/policy.json`）外，无外部散落输出目录。

2026-12-17 · stage: merge closeout · PLAN-1366 · outcome: links repaired。归档后复核发现计划正文 `16` 处本地相对链接仍按 `docs/plans/` 旧深度解析，且 [v06-m3-wave3.md](../../design/strategy/v06-m3-wave3.md) 的语言线分工行仍指向旧活动路径。本次仅修计划内 `design/specs/guides/scripts/crates/KNOWN-DEBT` 相对链接及该路线图链接；复核计划内全部本地链接可解析、全仓 `8` 处指向 1366 归档文件的反向链接均可达，不改实现、测试、规范内容或 `archived` 状态。

## 10. 待澄清事项

若 byte 字面量需改变全语言默认推导，先由数组语义维护者按 Design 80/82 判定。若四端现象已消失，仍须保留原形与合法/非法对照，不能凭总组绿色断言历史原因。
