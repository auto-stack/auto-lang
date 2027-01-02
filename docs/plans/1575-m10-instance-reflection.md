---
plan_id: PLAN-1575
status: executing
feature_name: m10-instance-reflection
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1539]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-incremental-driver]
current_step: 2
total_steps: 5
---

# [PLAN-1575] M10 · 实例只读反射与依赖环

## 0. 变更摘要

r1 · 沿用 1539 受检签名查询，向普通 Auto 编译期辅助函数提供当前实例可见的只读描述。先独立开发，待 1574 合入后同步共享入口。

## 1. 目标

从已决实例读取有序字段、代换后类型和可用签名，记录实际读取、未命中及可见性依赖。递归查询可诊断，普通递归声明和无关查询仍可用。

## 2. 架构方案

在 AAC 内以当前调用者和已核实例为输入，按用途投影只读描述，再交给受限的 Auto 读者。签名读取不需要函数体执行，反射本身不得授予求值、生成或发布权限。

## 3. 技术栈

Spark Linux ARM64，AAC 受检实例、元数据与增量查询，Auto 编译期读者。仅规划 auto-lang，显式启用 AACE，保持 RACE 默认、五份手写语法和双轨兼容。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 88](../design/88-v06-amp-comptime-and-generation.md#m10) · [M10 分案与依赖](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10) · [M9 语义交接](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)。

[1538](../reports/plan-1538.md) 的 [checked_facts.at](../../aac/semantics/instances/checked_facts.at) 已区分实例、位置、可用签名及依赖。[元数据](../../aac/semantics/meta/meta.at) 的 `fn_signature_line` 和 `record_shape_line` 处理静态投影。[原字段计数用例](../../crates/auto-lang/test/cases/language/16_comptime/evaluation-macros.case.ad#L554) 对 `T { x int; y int }` 返回 2，不能证明带实参、跨模块可见性或环检测。

[实例规范](../specs/auto-ac/aac-instantiation-and-cte.md) 与 [查询规范](../specs/auto-ac/aac-incremental-driver.md) 约束实际读取。1539 交付后先核签名查询和负依赖，再扩展字段描述。

## 5. 详细设计

1. 在 `aac/semantics/meta/` 按当前模块、已选声明、有序类型实参与代换结果投影稳定有序的可见字段和可读方法签名。读取权限按调用位置核验。隐藏字段不得泄漏名称、计数、类型或值，拒绝越界读取和未决元数据。保持已有字段查询语义和能力门槛。
2. 在 `aac/driver/query.at` 记录实际请求。整表依赖可见集合及顺序，指定字段依赖对应绑定和类型，缺失和空集合依赖相应查找范围。方法区分本体、扩展及已选泛型实例。签名读取不虚构函数体依赖。只读结果不携带可写句柄和执行许可，调用辅助函数仍走独立求值准入。
3. 类型依赖编译期结果时先检查实际用到的子图，结果可用再回填。按活动查询种类、实例和语义上下文判环。记录可复现的请求链及位置，拒绝未完成值回流，不缓存半页。成功、失败和取消均退出活动链。相同实例的已完成共享读取、可解析的合法递归声明及其他独立查询不构成依赖环。
4. 1574 合入前仅改本案模块与定向测试。同步后再接 `semantic_driver.at`、模块登记和 SDK 读者，复验两案。交 1576 只读结果，交 1578 实际读集及失效边界。

合入时回填 [M10 进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)和 Design 88 的实交边界，单列未验项。

### 规范增量

| delta_id | 操作 | 目标 | 变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-ac/aac-instantiation-and-cte.md](../specs/auto-ac/aac-instantiation-and-cte.md) | 由静态形状与签名查询扩至按调用者投影的实例描述，防止模板原型或私有字段误入 | AC-01 |
| SD-02 | modify | [docs/specs/auto-ac/aac-incremental-driver.md](../specs/auto-ac/aac-incremental-driver.md) | 区分集合、成员、缺失和活动依赖，保证查询可失效、可中止 | AC-02、03 |

## 6. 测试设计

以下为计划命令，实测进展见 §9。T-01 在专树按[共用制备约定](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)核定源版、依赖锁、前端、目标、工具及语料。每轮显式制备同源离线 SDK、CLI 和所需双模式 Gen1，绑定 `M7_C1_DIR`、`AAC1053_GEN1_DIR` 与本案绝对路径。专测拟新增于 `tests/m10/product/1575/`，`OUT` 每轮取 P 下新目录。制备和显式集成分列，新日常单例及包装含子进程与清理各 ≤10 秒。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m10/product/1575/replay.py --cli "$CLI" --sdk "$SDK" --out "$OUT"
python3 -B tests/m9/product/1538/replay.py --cli "$CLI" --sdk "$SDK" --out "$P/facts"
cargo t ace-aac-syntax ace-aac-gen1 ace-semantics ace-aac-incremental ace-facade
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

记录输入、实际子进程、返回码、产物摘要、各阶段次数与耗时。零用例、缺观察或回退 RACE 不能通过。首败与重放分记，条件跳过单列。work 与独立 review 均核定向用例、受影响完整组及必要集成。

| 用例 | 输入、实际入口与独立判据 | 验收 |
|---|---|---|
| V-01 | 同源重放 1091 字段数 2 与缺反射权限拒绝。以外部模块查询 `Doc<T>` 的 `T=int` 实例，核 pages、edits 两个可见 int 字段的顺序与签名，隐藏字段不出现。只改类型实参，核字段和方法代换结果随之变化。以同名本体与扩展方法核实际选择。 | AC-01 |
| V-02 | 对照当前模块和外部模块读者。区分合法空集合、未找到成员和无反射权限。遮蔽成员、撤去能力、替换实例身份，核可见性与诊断无泄漏。合法只读签名在不授执行许可时仍返回，真实执行与生成次数均为零。 | AC-01 |
| V-03 | 分别枚举、单读 pages、查询缺失 revision，随后新增公开 revision。对照实际依赖边和冷建，集合与缺失结论改变，pages 绑定保持。只移调用位置须重绑位置，体变签名不变。 | AC-02 |
| V-04 | 在真实查询调度器制造自环及两请求互等，核请求链、位置与无半页。再读独立实例并修复重试。类型依赖已决子图、菱形共享、合法递归声明均成功。未决、冲突、取消和耗尽分记，结束后活动链清空。 | AC-03 |

## 7. 验收标准

- AC-01 work · V-01、02 证明描述随实例和调用者变化，权限独立。
- AC-02 work · V-03 证明正负读集能区分集合与成员读取。
- AC-03 work · V-04 覆盖真环、非环、取消和恢复，诊断可追到源码。
- AC-04 review · 停写后独立复核冻结提交、V-01～04、SD-01～02 与 AC-01～03，核对实跑、遗漏、回退和告警，定稿规范影响。
- AC-05 merge · 在最新共同候选复核 §6 适用固定组并集与集成，核周期批验是否到期，更新规范和交接记录，归档并核清理。

## 8. 执行步骤

获准实施且前置合入后，从 Spark 已提交主线建 `~/autostack/.wt/lang-1575/auto-lang` 与 `plan-1575-dev`。登记 `P=$HOME/autostack/plan-artifacts/plan-1575`、用途与在途状态，组内只读兄弟仓不建链接。主检出只做簿记。

- [x] T-01 work · 接 1539。核 1539 已落地的读者与 1538 数据，拟定 `tests/m10/product/1575/` 的 V-01～04 语料、模块边界与可见性对照。
  - [✅ 已完成] 2027-01-02 · `351e9f0e63` · 已固定两模块七版本和查询边界，离线检查 4/4。见 §9。
- [x] T-02 work · 接 T-01。在 `aac/semantics/meta/` 实现独立投影与读集，定向复验 V-01～03。
  - [✅ 已完成] 2027-01-02 · `db0363a283` · 独立投影和读集已实测，11 组、67 次子进程通过，见 §9。
- [ ] T-03 work · 接 T-02。同步已合入 1574 的主线，在 `aac/driver/query.at`、共享驱动与 SDK 接编译期读者和判环。完成 replay.py，实跑 V-01～04、1574 兼容用例及 §6。
- [ ] T-04 review · 接 T-03。独立重放 §6，按 AC-04 记录结论和复现依据。修复回原树，重核受影响项。
- [ ] T-05 merge · 接 T-04。按 AC-05 复验、合入、沉淀、归档，核材料去向和专树守卫后清理。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1575 r1 · `outcome: pass`（规划）。以 `abb849267f` 的 Design 86 §2.2～3 与 Design 88 §1～2 为起点。用户已确认规划方向，尚未实施或验收。`next: work` 待 r1 获准并核 §8 前置交件。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1575 r1 按 `9fcbd43757` 的 §5～8 实施。`stage: work` · 1539 已通过[第二轮复审](../reviews/plan-1539.md#round2)并于 `e7dfabd691` 合入，[1569](../reports/plan-1569.md) 的交付记录 `adb09a1704` 对应现行主线 `9c466fd572`。`git range-diff adb09a1704~8..adb09a1704 9c466fd572~8..9c466fd572` 八项全部等价，核 13 个涉及文件与开工基面零差异。`e7dfabd691` 与 `9c466fd572` 均为本案基面 `568d0bf1e2c5113238ee6949283148f8d8ed071d` 的祖先。

Spark Linux ARM64 在 `~/autostack/.wt/lang-1575/auto-lang` 建 `plan-1575-dev`，同组只读 `auto-parser@ff72b3c7535c`、`auto-down@ec81459e1beb` 均 detached，`Cargo.lock` Git 对象 `38819bc88e42`。组内无链接。`~/autostack/plan-artifacts/plan-1575` 已按在途登记，主检出未提交的代码未带入。T-01 与 1574 并行，T-03 待 1574 合入后同步。

**开工核验。** `aarch64-unknown-linux-gnu`，rustc / Cargo 1.100.1，Python 3.12.3。AAC 前端目录 `tests/aac-syntax/fixtures/aace-frontend/aac` 的 Git 树 `f5b2dfc52648`，`grammars/auto-source.at` 对象 `05a84d78f16f`。在专树指定本组 `AUTO_PARSER_DIR`、本树 `CARGO_TARGET_DIR`、本案 `AUTO_PLAN_ARTIFACTS` 和 `TMPDIR`，执行 `python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation`，1/1 退出 0，整命令 4.254077 秒，未另拆阶段。`ace-source-cte` 依赖边 40/40 一致，M8 隔离零违规。本轮不含 SDK 制备、产品执行或固定组。

**T-01 · 2027-01-02 · `plan-1575-dev@5881d346cb` → `351e9f0e638e91dc459c2cbbcd4b90f596433adc`。** 在 `tests/m10/product/1575/` 提交两模块 `Doc<T>`、七版编辑、1088/1091/1362 既有语料、1539 `signature` 操作输入与原文字节区间。另备七组可见性对照、五版各三种读取（字段集合、pages、revision）、自环、互等、修复与菱形依赖样本。

**§10 核对。** [已有读者](../../aac/semantics/meta/meta.at#L481) 从受检调用和实例读取签名。签名键包含模块、声明、有序代换、签名、可见性与前端。返回的 `visible` 只证明签名可读。初查只看了[字段规则](../../grammars/auto-source.at#L3373)的显式配置，遗漏了 AAC 的配置继承，见下方校正。[字段枚举](../../aac/semantics/binding.at#L1212) 未按调用者裁剪。`internal` 是测试中的普通字段名，不表达权限。T-02 需从受检依据取得逐字段的可见范围，不能以样本预期、字段名或签名可见替代。若不能证明读取资格，保留未决或明确拒绝，禁止默认公开。

**专树验证。** Python 3.12.3，`-B`，以下为最终提交复跑，新增 4 项全过，无排除，无编译制备或等待。发现、启动与清理未单列。只验证语料及独立预期，实际投影、查询调度与产品 V-01～04、AC-01～03 未验。

| `python3 -B tests/m10/product/1575/test_corpus.py` | 判据 | 耗时（秒） |
|---|---|---:|
| `test_v01_substitution_and_method_origin` | 类型代换和同名方法来源 | 0.000273967 |
| `test_v02_visibility_and_callsite` | 原文位置、空集合、缺项和无权限 | 0.000127151 |
| `test_v03_edits` | 不同读集和编辑前后依赖变化 | 0.000032576 |
| `test_v04_cycle_inputs` | 闭环与可共享的非环 | 0.000131280 |
| 整命令 | 4/4 | 0.047138 |

`python3 -B tests/m9/product/1538/replay.py --self-test` 1/1，0.061503 秒。`python3 -B tests/m9/product/1539/replay.py --self-test` 1/1，0.075461 秒。新增检查和包装均在 10 秒内。`next: work` T-02。

**T-02 启动 · 2027-01-02。** 用户确认两案持续并行推进至独立复审、修复、合入和归档。保持 1570 → 1574 → 1575 的共享接线与合入顺序。基于本树 `351e9f0e63` 在 `target` 制备 `cargo build --jobs 2 --offline --locked -p ace-aac-syntax-conformance --features portable-frontend,m4-generated-driver,aac-semantics --bin prepare-native`（低优先级，CPU 8～10）。退出 0，74.096712 秒。`prepare-native` SHA-256 `5bc1a4dbab7703e15420dc269fdc1edaa4626d703569cb904a662b0249a7cf75`。后续按当前源码重制嵌入输入，定向验证投影与读集，等 1574 合入再同步共享驱动。制备日志位于本案 `$P/t02-dev-tools/`。以上为定向工具制备，包含既有依赖告警，需对照最终增量。未据此勾选 T-02 或验收项。

**T-02 · 2027-01-02 · 字段可见性依据校正。** [AAC 配置](../../grammars/auto-source.at#L128) 继承 `auto`。开工基面锁定的 [AAC 生成解析器](../../tests/aac-syntax/fixtures/aace-frontend/aac/aace_gen_parser.at#L9690) 中，规则 336 的分支为 880，步骤 1699～1704 中的 1700 解码为可选词元 75、字段 24，分别对应 [r-pub](../../tests/aac-syntax/fixtures/aace-frontend/aac/aace_gen_kinds.at#L1539) 和 [pub](../../tests/aac-syntax/fixtures/aace-frontend/aac/aace_gen_kinds.at#L5060)。因此可沿用声明字段自身的 `pub`。须以真实受检声明、调用者和当前读权限交叉验证。保留原裸字段作外部空集对照，加入显式公开 pages、edits 和新增 revision 的用例。未改变普通字段访问和现有语法。以上是静态核对，动态投影和权限拒绝仍待实测。

**T-02 · 2027-01-02 · `plan-1575-dev@db0363a2839feae6c4938e338ae348a84bfdc60f`。** 本案先以 `0b4cf93258` 固定显式 `pub` 和裸字段对照，实现在 `aac/semantics/meta/meta.at` 投影实际实例与可见字段、方法来源和读集。依据受检事实、工厂调用、原文重映射及返回的具名声明取值。真实绑定若先选不可见的第三模块扩展，读者不能自行切换到另一扩展。字段遮蔽方法时普通调用返回 `source.not-callable`，外部不可由反射获知隐藏字段。读者区分可见空集合、缺项和拒绝。未决类型、仍带类型形参的方法和无法重绑的原文调用点均拒绝。T-03 还需复核共享绑定、同会话权限、实际依赖和调度。

**定向制备。** 本案 `P` 及组内环境同 T-01。`nice -n 8 taskset -c 8-10 python3 -B "$P/probe-build.py" t02-6`，脚本 SHA-256 `ceb5a005bfc612b3a4a2628d260866deaee512fc5371337c07e55b4eb2560028`。从本树 `prepare-native.rs`、`semantic_driver.at` 生成外部临时入口，在实际 `build_checked_facts_page` 成功后核对入口模块、读权和上限，转至本案 `query_checked_projection`。绕开共享文件写入，不代替 SDK 验收。前两轮分别缺少动态库 E0463（0.030666 秒）、指纹类型不符 E0308（0.099699 秒）。修正后第 3～5 轮分别 86.202425、83.142920、93.075434 秒。第 6 轮 84.255161 秒，含 rustc 1.100.1 和同树 debug 依赖制备入口 3.741621 秒。临时生成 Rust 的 22456 条告警中，投影片段为命名 54、括号 21、可变标注 12，未用变量已经清零。正式验收还须核对生产构建告警。

- `meta.at` SHA-256 `2b6765be412b3624a6964e06409626a2cfde26dca7e5b81912376aededf5e031`
- 临时 `main.at` SHA-256 `c4864469826fb3f7db1b348d2a054fccbadebfa5b3e4a6b08a5856bb34374bda`
- `$P/t02-6/native/aac1047-driver.exe` SHA-256 `0283f574988e5aa15d54ced12ed59e806a89ae3e8f18807f68aa0c456feb1f22`
- `test_projection.py` SHA-256 `c15f6940b492828ebe510fada97d8367a93af7cd00d7136b3b9897fb99b3fc09`

**V-01～03 独立投影验证。** `python3 -B tests/m10/product/1575/test_projection.py --driver "$P/t02-6/native/aac1047-driver.exe" --out "$P/t02-6-directed/$name" --case "$name"`。核 `$P/t02-6-directed/*.log`，11/11 整令、67/67 子进程（60 次 `checked-meta`，7 次 `mir`），无排除。整令之和 31.812 秒，各含启动及清理，发现与清理未单列，最长子进程 0.720816 秒。1091 核 ABC 字节，未冒充 AAV 执行。

| name | 独立判据 | 子进程 | 整令秒，均通过 |
|---|---|---:|---:|
| signature | 未授字段权限仍可查 1539 签名，不授执行权 | 4 | 2.459 |
| v01 | 1091 同手写 2，异于 3，撤权无产物，int 与 bool 代换 | 8 | 2.644 |
| methods | 本体、扩展、同名及参数模式 | 8 | 3.134 |
| binding | 1538 实际普通调用选择、第三模块顺序、字段遮蔽 | 5 | 1.564 |
| v02 | 当前模块和外部模块、空集与隐藏项 | 8 | 3.966 |
| invalid | 实例、模块、位置、成员与操作错误拒绝 | 7 | 3.441 |
| bounds | 上限 65536 字节，实物 371 放行、370 拒绝，伪造入口拒绝 | 6 | 2.790 |
| changes | 隐藏项类型变化不影响外部枚举，公开顺序改变版本 | 6 | 2.973 |
| collection | 五版可见集合顺序与版本 | 5 | 2.950 |
| pages | 单读在移动、体变、新增及恢复后保持绑定，位置重绑 | 5 | 2.948 |
| revision | 未命中随公开和恢复而改变 | 5 | 2.943 |

`python3 -B tests/m10/product/1575/test_corpus.py` 4/4，整令 0.046 秒。`python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation` 2.868 秒，40/40，隔离零违规。`stage: work`，`next: work` T-03。正式 SDK、固定组、宿主撤权、活动链和 V-04 未验。1574 合入前仅继续独立用例与验收准备。

**2027-01-02 · T-03 之前的独立输入，仍为 2/5。** `51c740f371392f2711387e97be0ab6c2a6f18d39` 仅改本案测试。`doc/session.at` SHA-256 `0b55dddab31fa079fdd251bdd47d7e8c6855cbfe0e7732744d30f582f18b7d37`，含 1362 的普通递归 `fact(4)`。三批共 12 个请求分别覆盖自环、互等、独立实例、修复，缺项、冲突、未选分支、共享，以及取消、耗尽、恢复和后续独立读取。只向消费者提供查找请求与约束，独立预期留在测试端。尚未在同一进程证明调度、判环与恢复。

| 定向入口 | 结果及计时 |
|---|---|
| `python3 -B tests/m10/product/1575/test_corpus.py` | 5/5 整令 0.034 秒。V-01、02、03、04 cycle_inputs、04 requests 依次 0.000274607、0.000134624、0.000033424、0.000134432、0.000021328 秒 |
| 同上 `test_projection.py` 使用 t02-6 驱动及 `--case session` | 4/4，4.794 秒。142..150、196..206 分别为 I0 和 I1，跨实例签名键被拒 |
| `strace -f -qq -s 4096 -e trace=execve,execveat -o "$P/t03-inputs/trace.txt" -- python3 -B tests/m10/product/1575/test_projection.py --driver "$P/t02-6/native/aac1047-driver.exe" --out "$P/t03-inputs/trace" --case session` | 4.851 秒。`trace_tools.observe` 再测 4.870 秒。只有 Python 与四次本树 AAC。三批输入、快照及初步计数反控合计 0.047 秒，未拆分 |
| 读取上述轨迹，以 `trace_tools.verify_execs` 比对 `[python,d,d,d,d]`，d 为上述驱动 | 另核 4/4，整令 0.01 秒。原序接受，交换首两项、少一、多一均拒，依次 0.000292079、0.000142464、0.000119407、0.000141248 秒。此处不启动新驱动 |

以上整令含启动与清理，未另计发现与清理耗时，无排除。`$P/t03-io/` 为三批输入及临时进程轨迹所在位置。

**验收制备预查。** 在本案外部 `$P/t03-tools/` 保存分段制备命令。`bash -n` 和只读 `bash "$P/t03-tools/prepare.sh" r01 inspect` 通过，后者 0.05 秒。`python3 -B scripts/fixed-tests.py --select-only` 按 §6 原组名检查选择，未触发 Cargo 构建和运行。配置摘要 `505b712c725c671f3a59b0afb48b671bc5a9d4c4ae0434d10658844b08bcea5c`。双模式 Gen1 与三代认证分目录，认证目录写收据后不得添加兄弟文件。完整组还需单独制备 `AUTO_M7_CLOSURES_DIR` 和 `AUTO_PARSER_AUTO_NATIVE_BIN` 及清单。最终在最新候选核原组及各平台适用性，混合组不得将未执行部分计入 Spark 通过数。 选出 5 条 nextest 调用。

**2027-01-02 · 上游复审后的未决读集对照，T-03 仍待同步。** 1570 第一轮复审（主线记录 `4c2148c1f9`）的 F-1570-02 涉及转交事实冲突未被上报。`plan-1575-dev@f1e3cdda40191853ea20ed2aca536c4bfd0084c5` 只补本案测试。在四版语料中，`Doc` 与 `make` 都有模板 `PENDING 1`。字段类型缺失时，即使调用点末项为 `resolved`，定义仍未核准、实例不可用且只生成诊断页。临时驱动此时可能回到旧 1539 签名入口，`aac.meta-signature/1 STATUS ANSWERED` 不能充当字段答复。无关的动态调用有未知效果时，可读字段仍能正常返回。末字段引用外部不可见类型时，枚举和点读该字段均拒绝，不输出半页，单读 `pages` 仍正常，修复后恢复完整字段。正式 T-03 必须使用 `resolution_batch` 与 `assert_resolution_batch` 核同会话无错误复用、无签名兜底及恢复。

沿用 `$P/t02-6/native/aac1047-driver.exe`，校验 SHA-256 同上。`test_projection.py` SHA-256 `7eb05fa12eeec48088fa5bddec78f7a79499028e86ac71db1376e1b17aac9b19`。按 T-02 同命令用新输出目录实测，均计入启动和清理，未另拆发现。仅为分进程定向检查，未计入正式 SDK、同进程判环或合入验收。

| 定向检查 | 结果 | 整令秒 |
|---|---|---:|
| `--case pending --out "$P/t02-6-pending/pending"` | 14/14，4 次 facts、4 次 mir、6 次 checked-meta，单次最长 0.665338 秒，测试内 5.440313 秒 | 5.489 |
| `--case binding --out "$P/t02-6-pending-binding/binding"` | 5/5，复核普通绑定 | 1.561 |
| `python3 -B tests/m10/product/1575/test_corpus.py` | 5/5，V-01、02、03、04 cycle_inputs、04 requests 依次 0.000281041、0.000135824、0.000034032、0.000137952、0.000020992 秒 | 0.048 |
| `$P/t03-pending/` 下的四个快照和 `assert_no_partial` | 每版 3 个实际请求输入，10 种部分结果泄露反控，子项未单计 | 0.027 |

**2027-01-02 · V-02、03 属性与源位置，仍为 2/5。** 1570 二轮复审（主线 `b058a6d064`）后，静态核对 `168e4dbc3f` 中保留属性和含调度语法时展开模板的调整。原 `pending` 四版没有调度语法。`plan-1575-dev@33ff800486e340c3868a4adb00a1a873bef75680` 在已有位置移动对照中加入函数属性、普通字段属性及调用后的调度语法。原文 118..126 可读，仅删除属性后的 96..104 与连同换行删除后的 95..103 均拒绝。普通属性参数 `public = true` 不使隐藏字段公开。可见集合与签名键相同。

沿用本树 t02-6 驱动，`test_projection.py --driver "$P/t02-6/native/aac1047-driver.exe" --out "$P/t02-6-attributes/attributes" --case attributes` 经 `python3 -B` 执行，6/6，整令 4.200 秒，内含用例及清理 4.163865 秒。1 次 mir 和 5 次 checked-meta 依次 0.581468、0.598982、0.757241、0.756510、0.733682、0.734822 秒。`test_corpus.py` 5/5，整令 0.034 秒，V-01、02、03、04 cycle_inputs、04 requests 各 0.000274706、0.000133330、0.000034176、0.000130929、0.000020880 秒。无排除，未另计发现和清理。仅本树旧基面实跑，待同步 1574 后复验新版。

**2027-01-02 · V-01 实例与静态方法同名对照，仍为 2/5。** 1570 第三轮复审（主线 `d36188387b`）指出处理方法时要区分 `view-method` 与 `static-method`。对照 [类型检查器](../../aac/semantics/typecheck.at#L1153) 的普通实例查找，`plan-1575-dev@b667e598c90879129145d32fd85f2b90d4e9b039` 仅增加本案测试及说明。用 `twice() int` 和 `static fn twice(flag bool) bool` 区分接收者。本体为静态时选实例扩展，扩展为静态时选实例本体，分别与去掉静态项的读取结果和依赖边一致。仅有静态项时，实例调用报 `type.member` 且无 ABC，合法类型调用可编译，实例查询仍返回未命中。未增静态查询能力。

复用 t02-6 驱动，`python3 -B tests/m10/product/1575/test_projection.py --driver "$P/t02-6/native/aac1047-driver.exe" --out "$P/t02-6-static/static_receivers" --case static_receivers`。核 `$P/t02-6-static/static_receivers.log`，12/12，含 6 次 mir、6 次 checked-meta，无排除。整令 3.743 秒，测试和清理 3.709465 秒，最长子进程 0.403049 秒，发现未单计。仅本案原有基线，待共享接线后复验。

**2027-01-02 · 自举容量预查，T-03 仍待 1574 合入。** 1570 第四版 `f3005c7b0f` 的 Gen2 编译器入口 ABC 距 [8 MiB 上限](KNOWN-DEBT-AND-RISKS.md#L8230) 只余 3,615 字节，尚未扣除 [Bridge 帧头与实际元数据](../../crates/aac-bridge/src/protocol.rs#L344)。本案 T-02 临时驱动只验证投影，不能说明正式接线后的字节码和整帧可被接收。同步后核 1574 已交基线，接入后按共同候选重测双入口及整帧。保持既有限额和可见性、依赖、授权检查。

**2027-01-02 · T-02 直接传递已核实例，仍为 2/5。** `plan-1575-dev@e00976849c419a3adab41e923d5fd1523f1595f8` 仅改 `meta.at` 和本案定向测试及说明。签名核对完成后一次性交出实例编号、签名键、模板模块、声明模块编号、具体名和有序实参。失败不交出候选。投影不再生成并反解析 1539 文本报告，模块名复用 `semantic_tree.module_name_at`。校验原 1539 答复字段顺序、末尾换行、源码摘要和权限。覆盖无调用、错位置、错模块，以及基于实际页移除前端、重复实例或移除模板后的拒绝。投影仍只读实时页。

制备环境和脚本同 t02-6，`nice -n 12 taskset -c 8-10 python3 -B "$P/probe-build.py" t02-7`，88.355493 秒，含初次 rustc 5.066590 秒。驱动 SHA-256 `7fbc11dde82dafada526d14f81535945ea2122911f4a052d46be9a0783533439`，`meta.at` 为 `eca3f32cabaf5c4aebb590f954e1a952178613820ac598bbf1c9558620db5f98`。临时生成 Rust 22468 条告警，签名和投影函数内命名 55、括号 32、可变标注 12、未用变量 0，生产构建另核。

`python3 -B tests/m10/product/1575/test_projection.py --driver "$P/t02-7/native/aac1047-driver.exe" --out "$P/t02-7-directed/$name" --case "$name"`，同核及优先级。核 `$P/t02-7-directed/summary.txt` 和子项日志，16/16 组，112/112 次调用（89 checked-meta、19 mir、4 facts），无排除，整令合计 61.932857 秒，最长子进程 2.135704 秒，含启动清理，发现未另计。

| name | 次数 / 整令秒 | name | 次数 / 整令秒 |
|---|---|---|---|
| signature | 4 / 2.463834 | signature_rejections | 9 / 4.791362 |
| session | 4 / 5.687664 | v01 | 8 / 3.598887 |
| methods | 8 / 3.375213 | binding | 5 / 1.898997 |
| static_receivers | 12 / 3.651630 | v02 | 8 / 3.937537 |
| invalid | 7 / 3.897250 | changes | 6 / 4.156483 |
| bounds | 6 / 2.744890 | pending | 14 / 5.726933 |
| attributes | 6 / 5.487915 | collection | 5 / 3.405813 |
| pages | 5 / 3.392218 | revision | 5 / 3.716231 |

加强源码摘要断言后重跑前两组，两项均通过，2.443034 和 6.734690 秒，见 `$P/t02-7-final/summary.txt`。旧 t02-6 跑新拒绝组 4.761123 秒，核 `$P/t02-7-before/check.txt`，112 份新旧报告逐一比较模式和 SHA-256 一致（0.001622 秒）。`test_corpus.py` 5/5（0.034908 秒），`scripts/aace-module-dependencies.py --check --check-m8-isolation` 2.878650 秒，依赖 40/40，隔离零违规。仍为独立驱动验证，不计共享 SDK、同进程恢复、正式自举体积或固定组验收。

**2027-01-02 · V-03 方法签名与方法体，仍为 2/5。** `plan-1575-dev@be76f2ea84ce267dcdda07fa3e5467653b055f25` 分别对本体和扩展方法做四版对照。固定 `make(21)` 的 61..69 与普通调用，分别修改计算常量、增加 `print`、将返回类型从 int 改成 bool。每组四份 ABC（613、613、1276、613 字节）及普通调用依赖摘要均不同。只有加入输出的版本产生对应的 console 效果链和字节码标记。另起进程只授 `cte.meta.fields/v1` 读取签名，未生成 ABC 或输出标记。反射查找键始终相同，仅返回类型变化使签名版本更新。本体版本 `3ceb7a0cfc0a → 9d3f4cc135a9`，扩展版本 `758e1fa2e08f → 1ac2f899321d`。

`D=$P/t02-7-method-signature`，沿用 t02-7 驱动及核。`nice -n 12 taskset -c 8-10 python3 -B tests/m10/product/1575/test_projection.py --driver "$P/t02-7/native/aac1047-driver.exe" --out "$D/r2/$name" --case "$name"`。首轮误认为驱动标准输出应为空，method_body 与 method_extension 各 0.360348/0.561731 秒失败。核 A2R 驱动自身会输出 `value:0`，限定仅可含驱动返回状态后，两组各 8/8（4 mir、4 checked-meta），整令 4.096285/4.600185 秒，最长子进程 0.746476 秒。`test_corpus.py` 5/5，0.058093 秒。`trace_tools.observe` 重放 2.847552/3.248715 秒，各为 Python 和 8 次本树 AAC，输出摘要与读边一致。核 `$D/r2-summary.txt`、`$D/trace-summary.txt` 与分项日志，无排除，启动清理计入整令。此处只编译普通调用，未运行产物。SDK 计数与同进程失效仍待 T-03。

**2027-01-02 · V-01 同名查找与缺项，仍为 2/5。** 按 1570 六轮复审 F-1570-10 在 `be76f2ea84` 将方法声明和调用中的 `twice` 等长替换为 `count`。沿用 t02-7 驱动，`D=$P/t02-7-count`，`PYTHONPATH` 指本树 `tests/m10/product/1575`，`nice -n 12 taskset -c 8-10 python3 -B "$D/check.py" "$origin" "$case"`。changes、binding、missing 分别对本体/扩展运行，整令依次为 3.544/2.696、0.917/0.927、0.995/0.999 秒。6/6 组，14 次 mir、14 次 checked-meta，最长子进程 0.740260 秒，无排除。读键稳定，返回 bool 时两种来源均可用作条件，直接返回给 int 报 `type.return`，反射实际得到 bool。删除声明后普通调用报 `type.member`，无 ABC。合法的只含 twice 的项目查询 count 返回 `NEGATIVE`、`COUNT 0`。只验证原树的语义与投影。

**2027-01-02 · V-01、02 模板属性与跨模块可见性，仍为 2/5。** 1570 候选 `5f99ecf1fb` 修改泛型声明展开，新增对照只在 `pub type Doc<T>` 前插入一行 `#[attr(marker = true)]`（含换行 23 字节）。在本树 `be76f2ea84` 以 `c.DOC` 的 lib.at 和 `c.in_owner()` 的 main.at 分别核对。外部调用保持 79..87，只见 pages、edits，单读 internal 未命中。模块内读者从 224..232 移至 247..255，可见并能单读 internal，旧位置报 `meta.unresolved`。两版均选 `make_i32`，各自签名键与读边不变。普通编译的 ABC 分别为 866 和 692 字节，位置表之前的 582 和 488 字节分别与未加属性版相同。

`D=$P/t02-attribute-type01`，沿用本树 t02-7，`PYTHONPATH` 指本树 `tests/m10/product/1575`，`nice -n 12 taskset -c 8-10 python3 -B "$D/probe.py" "$scope" "$version"`。external base/attr、owner base/attr 四组整令依次 3.959/4.361/2.725/3.955 秒，4 次 mir 和 13 次 checked-meta，17/17，最长 1.150494 秒，无排除，启动与清理计入整令。此处仅核原树对照，T-03 可复用四组输入核合流后的真实属性展开与可见性。

## 10. 待澄清事项

T-01 由本案核当前可用的跨模块可见性表示及查询身份。优先沿用声明和模块规则，不增加公开反射语法。
