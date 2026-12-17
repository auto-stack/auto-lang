---
plan_id: PLAN-1367
status: archived
feature_name: M3 W3 A07b · 全局初始化顺序、失败恢复与所有权
author: [Codex]
created_at: 2026-12-16
updated_at: 2026-12-17
plan_revision: 2
supersedes_spec_components: [LFM-03@v0.6-m3, LFM-16@v0.6-m3]
new_spec_components: [language-parity@plan-1367-sd02]
touched_goals: [M3-W3-A07b]
affects: [auto-av, auto-a2r, auto-test-case]
current_step: 7
total_steps: 7
---

# [PLAN-1367] M3 W3 A07b · 全局初始化顺序、失败恢复与所有权

## 0. 变更摘要

r2 · 补 23 个工程逐端清单、初始化图追踪、失败代回滚和资源释放步骤。 保留 T-01～07、V-01～05 和原 AC、SD 的对应关系。

用 1085 的 23 个工程核对依赖顺序、状态共享与代际隔离。把 1262 的 13 条直接 AC 跳过和 9 条 A2R 未声明分别追到具体行为和责任路径。

## 1. 目标

受检依赖图与真实执行一致。初始化一次，失败不发布，下一次有效加载可用。显式移动后拒绝非法读取，回填后可再次消费。

## 2. 架构方案

`crates/core/src/source/packages/binding.rs` 构造 `init_order`、`module_init_order` 和 `module_init_fns`。检查 `crates/av/src/modules/packages.rs` 中 `cold_with_entry_detailed`、`run_value` 与 `global_cells` 对应的代际发布与回收、直接 AC 普通入口的实参和诊断、`crates/a2x-rust/src/lower_coll.rs` 的全局读写与真实初始化调用。

## 3. 技术栈

Rust、包图、AV 程序代、Typed MIR、A2R 静态标量与初始化包装器。普通开发基线为 Windows x64 MSVC。Linux 证据由专用 Linux 环境提供，Windows 不执行 Linux 或 WSL 用例。

## 4. 需求分析与背景调查

依据 [Design 78 §9](../../design/78-v06-aace-and-product-architecture.md#m3-wave3-language)、[M3 W3 总表](../../design/strategy/v06-m3-delivery-roadmap.md#wave-3)、[A07b 分工](../../design/strategy/v06-m3-wave3-language.md#a07b)、[仓库概览](../../specs/overview.md)和[语言矩阵](../../specs/auto-test-case/language-feature-matrix.md) LFM-03、13、16。专项合同见 [feature-organized-corpus](../../specs/auto-test-case/feature-organized-corpus.md)、[language-parity](../../specs/auto-av/language-parity.md)、[ordinary-language-and-stdlib](../../specs/auto-a2r/ordinary-language-and-stdlib.md)。

r1 取材于本仓 `fe9e44d049`。r2 在 `5a6f479f5c` 核过以下文件与入口。[1262](1262-ace-linux-language-modules-globals.md) 的 23 个 Case 在 AV 23、直接 AC 10、A2R 14 个启用检查，共 47。AC 有 13 项具名跳过，A2R 另有 9 项未声明，两者按 Case 交叉不得相加作失败数。A2R 已交付的模块全局限标量计算范围。

**并行与授权**　可先做适用性核对和 AV 专测。异包状态接 [PLAN-1366](1366-m3-package-identity-and-visibility.md) T-01，改绑定图接该案交回。独占 `11_modules/imports-globals.case.ad` 的增量，1366 的原输入和哈希在双方核准前保持。

本轮仅细化计划。实施时先核主检出当前授权和采用提交。1362、1363 已归档，参照 [1363 最终记录](1363-m3-call-defaults-and-closures.md#9-复审记录)，使用本树的实际分母。未获跨仓改动授权。

## 5. 详细设计

1. 冻结 23×3 按 Case 和端分列的清单，另列 `1122.legacy-global`。AC 原因按 1262 分 4 项解析/文本范围、7 项嵌套捕获、2 项前向/未定义。还原检查时保留旧 issue、原始期望及样本身份。只有适用性和原要求的双平台运行成立，才把原跳过转成通过。
2. A2R 的 `owned-global-move`、`read-moved-global`、`read-moved-dependency-global`、`reassign-moved-global`、`string-global-replacement`、`list-global`、`variant-global`、`closure-global`、`object-global` 逐项列值类、写入、转移和销毁需求。未声明保持未声明。若当前合同已要求某行为，补检查和实现。扩展静态所有权需另行裁定。
3. 用可辨副作用核真实初始化函数顺序与次数。在旧代可用时加载写入过资源后必然失败的候选，观察失败后仍指向旧代，重试用新单元。分开检查编译期环、运行期失败与读已移动值。

### 5.1 T-01 · 从 23 个 Case 建立 69 格台账

读 [原作者文件](../../../crates/auto-lang/test/cases/language/11_modules/imports-globals.case.ad) 和 [1262 原始核对](1262-ace-linux-language-modules-globals.md)。先按文件枚举所有 ID，再按每个 ID 左连接 AV、直接 AC、A2R。不要先丢弃跳过行或只按 `1085` 前缀筛选。下表省略 `av.parity.1085.` 前缀，legacy 行写全名。

| 同一组内的 ID | 个数 | AV | 直接 AC 基面 | A2R 基面 |
|---|---:|---|---|---|
| `multifile-call`、`missing-import`、`dependency-reexport-alias`、`private-import`、`cyclic-import` | 5 | 启用 | 启用 | 启用 |
| `legacy.17_modules.001_use_fn`、`script-import`、`dependency-script-refusal`、`competing-entries`、`initializer-cycle` | 5 | 启用 | 启用 | 启用 |
| `module-global-once`、`diamond-initializer-order`、`same-module-name-in-two-packages` | 3 | 启用 | 跳过，解析或文本范围 | 启用 |
| `forward-initializer` | 1 | 启用 | 跳过，未定义绑定 | 启用 |
| `read-moved-dependency-global` | 1 | 启用 | 跳过，解析或文本范围 | 未声明 |
| `string-global-replacement` | 1 | 启用 | 跳过，未定义绑定 | 未声明 |
| `owned-global-move`、`read-moved-global`、`reassign-moved-global`、`list-global`、`variant-global`、`closure-global`、`object-global` | 7 | 启用 | 跳过，嵌套捕获 | 未声明 |

基面对账为 47 RUN + 13 SKIP + 9 未声明，共 69 格。9 个未声明的 Case 同时落在 13 个 AC 跳过的 Case 中，但对应不同后端。每格保留 `case/check/recipe/state`、来源哈希、原原因与本轮处理。用材料目录中的清单副本删除一个 RUN 或把一个未声明写成 PASS，确认对账能发现变化。`av.parity.1122.legacy-global` 在 `03_numbers/wide-unsigned-conversion.case.ad`，另列一行组，不能并入 23 的分母。

### 5.2 T-02 · 逐层查首个错误

1. 接 1366 的虚拟路径和包键。先打印到测试断言消息或本案记录，列出依赖边、`init_order`、`module_init_order` 及 `module_init_fns` 的映射。实际函数列表取自绑定结果，不能在测试里自行排序掩盖错误。
2. 前向例先读 right=40 再得 left=42。钻石例共享 leaf 只调用一次，AV 事件序列严格是 `aba` 且结果 42。分别核标记次数、先后与结果。无关文件重排后仍应满足既有确定顺序。合法分支只读一次后再读，不得重复初始化。
3. 同名两包第一轮 bump 分别为 4 与 2。对比实际包键和全局格分配。若两端状态混用，先用 1366 的无状态同名包区分别名错误和分配错误。导入环与全局依赖环各自保留原例、首诊和入口未执行证据。
4. 图已错时先核 `crates/core/src/source/packages/binding.rs` 的依赖提取和排序。图正确而 AV 错时查 `crates/av/src/modules/packages.rs` 中初始化调用表及发布时机。仅 A2R 失真时核生成的初始化包装、`GlobalRead` 和实际访问器，不在共享前端添加后端特判。

### 5.3 T-03、T-04 · 把旧代、失败代和新代分开持有

先读 [packages.rs](../../../crates/av/src/modules/packages.rs) 的 `packages_av_init_failure_keeps_no_half_state` 与 `ordinary_packages_keep_owned_globals_per_generation`。前者用标量和除零证明失败回滚，后者用持有文本的闭包证明代际所有权。沿用真实加载与执行入口。不要用测试内的模拟状态机代替它们。

| 次序 | 操作 | 不变量与反例 |
|---|---|---|
| 1 | 保留已成功加载的旧对象 A。用原 owned 闭包及 hit 计数器运行一次 | 第一次结果 42。当前仍有活的全局闭包，原测试 `arena.live() == 1`，此时强求零会误判 |
| 2 | 单独建立候选 B。在已写入资源后触发真实初始化失败。先用原 `a=7`、`1/z()` 对照，再加拥有值 | 确认在失败前已写入，入口标记仍为零。保留 trap、未初始化状态、栈帧归零与候选资源释放。占位值按类型判断，不能要求所有值均为 int 0 |
| 3 | 再次执行 A，单独重试 B | A 在原计数器上继续得 43。B 重试时没有半初始化数据。另用事务回滚原例核对失败事务内的自增没有发布 |
| 4 | 修正失败输入，建立新代 C。按原例用 `PackageStore::prepare` / `restore` 冷恢复 | C 从独立单元开始，保留成功初始化次数和下一次读取。结束时再核最后一个持有者释放，区分正常存活与泄漏 |

原移动对照中 `owned-global-move` 为 42，直接和经依赖读取已移走的值均为 `run/av.trap.global-moved`，回填后 `reassign-moved-global` 为 47，文本替换 `string-global-replacement` 为 5。核回填前读取确实失败，回填后只见新值，关闭时无重复释放。A2R 仅对声明且适用的值类签收。不要用 `--target` 命令强跑未声明或全跳过的行。

**路线交接**　向 A08 交失败恢复与释放样本，向 A09 交清单、已修与未验行。模块归因不挪动 `D-1144-01` 的其他家族。合入后更新 [W3 语言排期](../../design/strategy/v06-m3-wave3-language.md#a07b) 和总表链接。

### 规范增量

下列为拟交付增量。复审按实际变更核对文档路径和影响字段，同一规范分段接续，实跑数字留在本计划。

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-test-case/language-feature-matrix.md` | LFM-03/16 的旧 A05 归因更新为逐端适用性、真实初始化入口和失败恢复覆盖 | 保留原历史口径 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/auto-av/language-parity.md` | 在 PLAN-1085 代际合同补钻石、失败不发布、回填与恢复的判据 | 核实实际副作用和最后持有者 | AC-02、AC-03 |

## 6. 测试设计

**读法**　先看 [执行指南](../../guides/m3-wave3-language-execution.md#groups) 和本案 §5。按 T-01～04 分开做对照，T-05 汇总。不要整段无条件运行。下方 `$P` 使用计划材料目录下的示例轮次，执行时换成未占用的新轮次。

以下均为待执行项。下列命令列出一个原例及完整公共组。按同一命令替换 Case 和目标，在独立子进程使用本次清单的工具。首次失败先保存原结果，修复后重建清单并换用新输出目录。

| 编号 | 输入与入口 | 必须观察到的结果 | 验收 |
|---|---|---|---|
| V-01 | 从 1085 原作者与 1262 冻结表逐行比较，取出前向、嵌套捕获、文本及值类代表做最小复现 | 同一行区分启用、跳过、未声明和实际执行。原 13 与 9 全部可追。错误地删一行或把未声明当 PASS 时对账失败 | AC-01 |
| V-02 | `module-global-once`、`diamond-initializer-order`、`forward-initializer`，交换无关文件的输入顺序 | 适用端分别得到 42。AV 钻石轨迹为 `aba`，共享叶仅调用一次。前向依赖读到 40 而非默认零值。区分加载与后续重复读取 | AC-02 |
| V-03 | `same-module-name-in-two-packages` 与 `initializer-cycle`，对照导入环 | 两包 bump 结果为 4、2，合成 42。初始化环 `resolve/source.module-init-cycle`，导入环 `source.module-cycle`，均不得运行入口 | AC-02 |
| V-04 | AV 的有效旧代 → 写入资源后初始化失败 → 修正重试 → 关闭与新会话 | 候选入口未执行，旧代仍能读取原值。失败候选持有量归零，重试仅运行一轮初始化，下一会话无残留。用代标识、标记和释放计数共同判断 | AC-03 |
| V-05 | `read-moved-global`、`read-moved-dependency-global`、`reassign-moved-global` 与替换已有值 | AV 未回填的直接及依赖读取为 `av.trap.global-moved`。回填后按原预期读取新值，旧拥有值只释放一次。AC/A2R 按适用性分列 | AC-01、AC-03 |

**第一轮定向。** 从两个已有原生测试起步。先保留原终态，再以独立命名的测试补候选失败与恢复场景。每次核 nextest 实际选中数，遇到非零先读失败和终态。

```powershell
$P = "D:/autostack/plan-artifacts/plan-1367/auto-lang/before-01"
cargo t ace-av --prepare-only
cargo t ace-av --test-name packages_av_init_failure_keeps_no_half_state --out "$P/init-trap"
cargo t ace-av --test-name ordinary_packages_keep_owned_globals_per_generation --out "$P/init-owned"
```

公共单例用下方命令。钻石例的直接 AC 是原跳过，用 `initializer-cycle` 作直接 AC 的拒绝对照。用 v2 清单的 `case_file` 定位作者文件，先查原始标签，再按运行报告记录真实状态。已批准范围内的缺陷需修复。任何跳过转启用按 §5 的双平台条件处理。

```powershell
# 沿用本轮 $P。修改后重新准备时，先将 $P 换成新的轮次。
$groups = @('case-av-language-parity', 'case-ac-language-parity', 'case-a2r-language-parity')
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
} -Args $P,"av.parity.1085.diamond-initializer-order","av"
if ($LASTEXITCODE -ne 0) { throw "record seed failure before continuing" }
# T-05 核对本轮清单和原始报告后，再执行以下完整公共组。
cargo t @groups --run-prepared "$P/prepare/prepared.json" --out "$P/verify"
```

**职责组**　`cargo t ace-source ace-av`。绑定或初始化语义改变时加 `ace-semantics ace-lowering ace-native ace-a2x`，涉及运行时释放加 `ace-runtime`。候选需改变 1262 双平台结论时按该案入口在专用 Linux 环境补验，缺证维持原状态。具体命令按 [固定组清单](../../../scripts/test-groups.toml) 取并集。开发先跑反例及受影响完整组，复审定向核实，合入前在冻结提交验证并集。批量窗口与其他 Agent 错开。

按修改前后各自对应的清单核对 Case、check、recipe、源码和预期哈希。核对每组 `report.json` 与驱动 `results.json`，AV、直接 AC 与 A2R 各自证明结果和拒绝，A2R 成功例需真实 rustc 和产物输出。未执行和跳过单列，首次失败与隔离重放并存。保留原样本、预算和平台条件。分别记录发现、执行、排除数与准备、发现、运行、清理和总耗时。

## 7. 验收标准

- AC-01 · work · 23×3 逐格守恒。13 个 AC 跳过和 9 个 A2R 未声明逐项有依据、处理与重验条件。
- AC-02 · work · 依赖顺序与实际值、副作用、包隔离和两类环诊断一致，承诺内问题有改前改后复验。
- AC-03 · work · 有旧代、新代、失败代、回填和关闭的资源证据，可区分半发布、重复初始化与重复释放。
- AC-04 · review · 独立沿 §2 路径复核 V 项和负控，核原有诊断与范围、告警、格式、遗漏、债务和 SD 对应关系。承诺内的失败或缺证未解决则保持执行中。
- AC-05 · merge · 冻结并集及子项可对账，合入与规范落点同版。核对批量台账、归档、链接、材料归属和清理。

## 8. 执行步骤

确认实施后用 `D:/autostack/.wt/lang-1367/auto-lang`、`plan-1367-dev`，按组补 auto-down。登记计划材料根目录的 owner、用途和状态，`$P` 指向其中的本轮目录。任务簿同步下列 ID 和依赖。正文进度留主检出，代码和测试在专树。

- [x] T-01 · work · 无前置。核 `11_modules/imports-globals.case.ad`、1262 和当前清单，复现 V-01 并登记每项适用性，单列 1122（AC-01）。
  - 本步交付　`check_69_ledger.py` 对 `inventory.json` 与 `inventory-final.json` 严格验证 23 Case × `{av, ac-direct, a2r}` = **69 格守恒（47 RUN + 13 SKIP + 9 UNDECLARED）**：AV 23 RUN；AC 10 RUN + 13 SKIP（4 解析/文本、7 嵌套捕获、2 前向/未定义，`D-1144-01`/`D-1144-C1`）；A2R 14 RUN + 9 UNDECLARED（[1262](1262-ace-linux-language-modules-globals.md) 非标量边界）。负控：`neg1` 删 1 条 RUN → 捕获 `drift: {'RUN': 46, 'SKIP': 13, 'UNDECLARED': 10}`；`neg2` 将 `1085.list-global` a2r 伪标为 RUN → 捕获 `drift: {'RUN': 48, 'SKIP': 13, 'UNDECLARED': 8}`。`av.parity.1122.legacy-global` 另列于 `03_numbers/wide-unsigned-conversion.case.ad`（AV/A2R/A2PY PASS、AC `D-1144-C1` SKIP）。基线定向 `packages_av_init_failure_keeps_no_half_state`（14.398s）与 `ordinary_packages_keep_owned_globals_per_generation`（13.948s）PASS，三端种子（av diamond、ac cycle、a2r diamond）PASS。
- [x] T-02 · work · 接 T-01 和 1366 的包键。`crates/av/tests/cases/module_packages_960.rs::packages_1367_v02_v03_init_order_diamond_dual_packages_and_cycles` 沿真实 `compile_package_product_auto` 与 `PackageAvTarget` 核前向依赖（`right=40`→`left=42`）、钻石 `leaf`/`left`/`right`/`main` 之实际 `module_init_order` / `module_init_fns`（`leaf` 严格在 `left`/`right` 之前）、冷启 `"aba"` trace 与 42、复跑空 trace 不重初始化、输入逆序同序/同 `input_hash`、有状态同名双包 `one::values`/`two::values` 单元键与独立槽（42→53）及 `source.module-cycle` / `source.module-init-cycle`（V-02/V-03）。
- [x] T-03 · work · 接 T-01。`packages_1367_v04_generation_a_b_c_owned_failure_rollback_and_restore` 与 `packages_1367_v05_moved_global_traps_refill_and_replacement` 验证旧代 A（`arena_a.live() == 1`→42/43）→失败候选 B（写标量 `a=7` 与 owned `Str="leak-check".clone()` 后触发 `1 / z()` 除零：`DivByZero`、`!initialized()`、`frames_remaining == 0`、`entry_ran == 0`、全局槽全回 0 且 **`arena_b.live() == 0` 零泄漏**）→B 重试仍干净→A 事务回滚 `Err(())` 不发布自增（维持 44）→`PackageStore::prepare`/`restore` 冷恢复与新版 C（2.0.0）独立 42→最终全 drop `arena.live() == 0`；并覆盖 `owned-global-move`（42）、直接及依赖 `read-moved-*`（`TrapKind::GlobalMoved`）、`reassign-moved-global`（47）与 `string-global-replacement`（5，最终 `live() == 0`）（V-04/V-05，产品代码零缺陷无需改动）。
- [x] T-04 · work · 接 T-02/03。核实 23 例在 4 条 parity 车道各自启用检查全通过（AV 23/23 PASS、AC 10 RUN PASS + 13 SKIP、A2R 14/14 PASS、A2PY 23/23 PASS），13 条 AC 跳过（`D-1144-01`/`D-1144-C1`，重启用需双平台实跑）与 9 条 A2R 未声明（1262 非标量全局边界）及 `1122.legacy-global` 均保持原契约，`imports-globals.case.ad` 原输入/哈希未改动。
- [x] T-05 · work · 汇齐 T-01～T-04，冻结代码实跑完整职责组与 4 条 parity 车道，起草并落位 SD-01（`language-feature-matrix.md` LFM-03/16）与 SD-02（`language-parity.md` PLAN-1085 段），AC-01～03 全部满足：

  | 验证集合 | 实跑结果与观察细节 |
  |---|---|
  | 定向新增专测 | `ace-av --test-name packages_1367_`：3/3 选中且 PASS（Driver 14.751s） |
  | Rust 职责组（冻结） | `ace-source`：1430/1430 PASS（excl 1，prep 1.53s，run 13.027s）；`ace-av`：2592/2592 批全 PASS（excl 1，prep 6.62s，run 201.273s）；总 Driver 224.069s |
  | Parity 4 车道与清单（冻结） | `identity-inventory` 805 Case / 3053 checks（`0` load_errors、`0` coverage_gaps），69 格守恒 `47 RUN + 13 SKIP + 9 UNDECLARED` 成立；`case-ac-language-parity` 622/622 PASS（85.723s，`11_modules` 10 PASS + 14 SKIP）；`case-a2r-language-parity` 654/654 PASS（87.383s，`11_modules` 14 PASS）；`case-a2py-language-parity` 665/665 PASS（108.841s，`11_modules` 23/23 PASS）；`case-av-language-parity` 735/737（96.624s，`11_modules` 23/23 PASS，批内 2 条存量 PyTorch `av.resource.execution-wall` `ERROR`：`py.slicing.1127.numpy-torch` 与 `py.float-args.1129.torch-lr-computed` 隔离重放均 PASS exit=0，批横幅保留不充 PASS） |

  **交接 A08 / A09**：失败回滚最小复现见 `packages_1367_v04_generation_a_b_c_owned_failure_rollback_and_restore`（候选 B 写标量 + owned `Str` 后 `1 / z()` 除零）；回填重用最小复现见 `packages_1367_v05_moved_global_traps_refill_and_replacement`（`take(packet.move); packet = Packet("again".clone())` → 47）；69 格逐格台账、`1122.legacy-global` 与 Windows-only 排除边界已固定于 `LFM-16` 与 `PLAN-1085` 增量，交 A08/A09。

- [x] T-06 · review · 接 T-05。独立复核 §5～7 及真实差异，填规范影响和 §9，核 AC-04（`rustfmt --check` 通过、`module_packages_960.rs` 新增代码零告警、零调试残留、零 workaround、未扩大 `#ignore`、69 格及 SD-01/SD-02 对账成立）。
- [x] T-07 · merge · 接复审通过的候选。冻结并验受影响并集，合入、沉淀规范与交接、归档本计划。先经 wt-guard，再清理专树和已对账材料并刷新登记，核 AC-05。
  - 交付提交 `7e85c42a02b4808bba6304c4f07cc4e62292b0c0`，合入 `master` 提交 `30fced07f967f07357e8e4c572810a3d5da219e8`；`wt-guard.ps1` 验证 `D:/autostack/.wt/lang-1367/{auto-lang,auto-down}` 均输出 `clean`（无 reparse point）后已移除双 worktree、组目录 `.wt/lang-1367` 与分支 `plan-1367-dev`；已删除暂存目录 `D:/autostack/plan-artifacts/plan-1367`（共 `10825` 文件 / `1229612515` 字节，无具名持有）并刷新 `.retention/policy.json`；本计划归档至 `docs/plans/archive/1367-m3-global-initialization-and-ownership.md` 并同步 [language-feature-matrix.md](../../specs/auto-test-case/language-feature-matrix.md)、[language-parity.md](../../specs/auto-av/language-parity.md)、[v06-m3-wave3-language.md](../../design/strategy/v06-m3-wave3-language.md) 与 [v06-m3-delivery-roadmap.md](../../design/strategy/v06-m3-delivery-roadmap.md)。

## 9. 复审记录

2026-12-16 · stage: new · PLAN-1367 r1 · outcome: pass · next: work（确认实施后从 T-01 开始）。本次只核对计划依据、源文件、固定组与依赖。未执行产品测试，独立终审待办。

2026-12-17 · stage: new · PLAN-1367 r2 · outcome: pass · next: work（确认实施后从 T-01 开始）。补 23 个工程逐端清单、初始化图追踪、失败代回滚和资源释放步骤。 本次仅核计划与命令，未执行产品测试。

2026-12-17 · stage: review · PLAN-1367 · outcome: pass · next: merge。独立复审对照 `plan-1367-dev` 变更（`crates/av/tests/cases/module_packages_960.rs` +420 行，`imports-globals.case.ad` 与产品源码零改动）：① V-01 69 格守恒（47 RUN + 13 AC SKIP + 9 A2R UNDECLARED）及双负控、`1122.legacy-global` 独立行均已核对；② V-02～V-05 三大新增 AV 集成测试实跑全绿（`packages_1367_*` 3/3），证明 `module_init_order`/钻石单次初始化、有状态双包隔离、双环诊断、失败候选 B 标量与 owned `Str` 零泄漏回滚、A 事务回滚、冷恢复 C、移动陷阱与回填/替换释放；③ 冻结职责组 `ace-source`（1430/1430）、`ace-av`（2592/2592）与 4 条 parity 车道（AC 622/622、A2R 654/654、A2PY 665/665、AV 735/737 + 2 PyTorch 隔离重放绿）均通过；④ `rustfmt --check` 清、零新增告警、零新增跳过；SD-01/SD-02 已落位，准予合入与归档。

2026-12-17 · stage: merge · PLAN-1367 · outcome: pass · next: archived。已合入 `master`（交付 `7e85c42a02` / 合入 `30fced07f9`），`wt-guard` 双树 `clean` 并移除工作树与 `plan-artifacts/plan-1367`（`10825` 文件 / `1229612515` 字节），规范（SD-01/SD-02）、路线图与归档收口。

2026-12-17 · stage: merge closeout · PLAN-1367 · outcome: links repaired。归档后复核发现计划正文 `21` 处本地相对链接仍按 `docs/plans/` 旧深度或归档内重复的 `archive/` 前缀解析，且 [v06-m3-wave3.md](../../design/strategy/v06-m3-wave3.md) 的语言线分工行 1367 链接仍指向旧活动路径。本次仅修计划内 `design/specs/guides/scripts/crates` 相对路径、同目录 `1262`/`1363` 链接及该路线图链接；复核计划内全部本地链接（含本回执 `23` 处）、`6` 处锚点全部可解析，全仓 `6` 处指向 1367 归档文件的反向链接均可达，不改实现、测试、规范内容或 `archived` 状态。

## 10. 待澄清事项

A2R 拥有型静态全局扩面由语言与 A2R 维护者提出初始化、别名、回收及重入方案后交用户裁定。本案保持已批准边界。旧跳过若证实属于当前承诺则保持执行中至修复并取得所需证据。
