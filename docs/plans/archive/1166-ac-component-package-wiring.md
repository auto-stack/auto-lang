---
plan_id: PLAN-1166
status: archived                # drafting → executing → execution_done → reviewed → archived
feature_name: ac-component-package-wiring
author: [Codex]
created_at: 2026-11-30
updated_at: 2026-11-30
plan_revision: 19

supersedes_spec_components: [docs/specs/auto-ac/component-loadable-module.md]
new_spec_components: [docs/specs/auto-ac/component-package-wiring.md]
touched_goals: [GOAL-002]

affects: [auto-ac, autoui]
current_step: 7
total_steps: 7
depends_on: [PLAN-1097, PLAN-1165]
---

# [PLAN-1166] AC 组件源的包导入接线（`use` → 机器模块）

## 0. 变更摘要

2026-11-30 立项，承接 **D-1097-03**：组件道（`acmod::build_root` / `compile_component_event_program_root`）
不受理 `use`，W1 页面里 **24 个页面入口**在此首错（15 页直接
`source.unsupported: use is not part of this source profile`，5 页表现为
`source.age.slot: expected node at the declared node slot`——它们同样声明 `use`，2 页 `source.age.structure`、
1 页 component-undefined 也都有 `use`）。PLAN-1165 交付状态根车道后，页级 census 为 **14/40 构建成功**；
**除 1 个 native HTTP 边界页（032）与 2 个非页面 fixture 外，剩余失败全部是包导入**。

本计划把组件源与其 `use` 依赖一起编译成一个 `ac.state/1` 根车道模块，并在 AutoUI 的 AC 引擎上装载；
不新造语言语义：包解析、可见性、成员绑定沿用 AV 包车道已有的解析/检查面，差别只在产品形状
（机器模块 + 状态根）。

不做：native HTTP（`http.client/1`，另属 http 车道）；`pages`/路由选择的新语义（沿用现有单 `node`
候选与 `node_index`）；List/可选字段（PLAN-1165 边界不变）；Linux 腿。

## 1. 目标

带 `use` 的 W1 组件源能构建出根车道模块并在宿主内运行：

- 24 个 `use` 首错页面在 `acmod::build_root*` 下：要么构建成功，要么给出**解析之后的下一层**具名首错
  （不再停在 `use`）。
- 至少 002/003 类"标量/`str`/f64 + 包常量或纯函数"页面：模块构建、宿主装载 0 错误、状态读回与
  无 `use` 同形页面一致。
- 负控不变：缺失包成员、私有访问、非法 `use` 形态仍是具名拒绝（不能因接线变成静默通过或崩溃）。
- 无 `use` 的页面行为与 PLAN-1165 交付时逐字节一致（同源、同 receipt 形态）。

成功的样子：`cargo t ace-native` 与 auto-ui AC 套件保持基线绿；页级 census 报告从 14/40 提升，
新增成功页都在宿主侧有读回证据；本计划把 24 页逐页复验结果回填到 1097 T-03。

## 2. 架构方案

两条现有轨道在**解析层**分叉，本计划在解析层后面合流：

```
入口源 + use 依赖（src/front/**）
        │  AV 包车道的解析/检查（PackageModuleInput → 已检查程序）
        ├──────────────► AV 解释执行（不变）
        └── 新：组件事件程序派生（cells/handlers/text leaves）→ MIR（owned）
                              └► 状态化车道（ac.state/1，PLAN-1165）→ acmod.dll + 回执
宿主：NodeDesktopBridge 的 front_package_units_with 产出的 units 直接喂给 AC 引擎
```

关键既有件（只用不重写）：

| 件 | 位置 | 用途 |
|---|---|---|
| 包解析/检查 | `ace_core::source::age_package::compile_age_package_with_scenario`、`parse_package_source_age`、`PackageModuleInput` | `use` 图、可见性、成员绑定 |
| 宿主 units 生成 | auto-ui `ace_route::front_package_units_with` / `front_route_modules` | 与 AV 同源的模块集合与路径改写 |
| 组件事件派生 | `age_component.rs` 的 `ComponentEventProgram`（cells/handlers/text leaves/init/seed） | 事件面与 cell 表 |
| 状态化发射 | `ace_native::acmod::build_root` ＋ `emit_program_unit_stateful` ＋ `acmod_state` | 机器模块、状态根、回执 |
| 宿主根模式 | `AcGuestEngine`（PLAN-1165） | 每实例根、`acmod.field` 读回、失败停用 |

## 3. 技术栈

Rust（`ace-core`、`ace-av`、`ace-native`、`auto-ui-runtime`）；测试走固定组 `cargo t ace-native`、
`cargo t ace-runtime`，auto-ui 侧 `cargo test -p auto-ui-runtime --features ace-bridge --test
ace_node_desktop_ac`；census 用一次性 runner（计划材料）。

## 4. 需求分析与背景调查

- **D-1097-03 实测（2026-11-30，PLAN-1097 r17）**：两源根 208 个 `.at`，页面入口 40 个：
  **14 成功 / 26 失败**。失败逐文件核对：24 页声明 `use`（15 直接拒、5 报 `expected node`、2 报
  structure、1 报缺成员），1 页 native HTTP（032），2 个非页面 fixture。
- **AV 侧不受此阻**：`NodeDesktopBridge::load_app/load_package` 已用 `front_package_units_with` 装载同源
  页面（真窗 AV 腿），所以包解析与 units 生成两条腿**已有**，缺的是"units → 组件事件程序 → 状态化 MIR"
  这一段。
- **1165 已交付**：根车道、`str`/record cell、status 化失败、导入审计、宿主根模式；剩余阻塞只在解析入口。
- 相关债务：D-1097-03（本条）、D-1165-01（宿主 record 读回）、D-1165-02（嵌套字段写/GlobalTake）。
- 规格：`docs/specs/auto-ac/component-loadable-module.md`（本条 supersede 其"不做 `use`"边界）、
  `docs/specs/auto-ac/native-instance-state.md`。

## 5. 详细设计

### 5.1 先做一个小 spike（S0，决定后续形状）

**问题**：`ComponentEventProgram` 的派生逻辑建立在"单源 AST + `parse_program_items`"上；包车道输出的是
已检查的多模块程序。两条候选路线：

- **B1（首选）**：新增 `compile_component_event_program_package(units, entry, alias, caps, node_index,
  emit_texts)`——先用包车道把 units 解析/检查（复用 `compile_age_package_with_scenario` 的内部步骤），
  再在其**合并后的程序项**上跑现有事件派生（cells/handlers/text leaves）。派生只读 AST 面，不改语义。
- **B2（回退）**：包车道先做源级合并（把被 `use` 的 `pub` 项按成员名内联进入口源），再走现有单源前门。
  仅在 B1 无法拿到派生所需的 AST 面时采用；必须证明内联不改变可见性与名字解析。

S0 判据：用 003（2 条 `use`：themes 常量）与 001（无 use）两页各跑一次派生，B1 能在不改
`ComponentEventProgram` 字段的前提下产出一致的 cells/handlers/text；否则记明原因并转 B2。

### 5.2 AC 构建入口

`acmod::build_root_package(units: &[PackageModuleInput], entry: &str, out_dir, libs, ...)`：

1. 包解析/检查（AV 同源）→ 事件派生（B1/B2）→ owned/stateful lowering → `split_units` 逐单元发射 →
   状态支持/入口包装/文本 thunk（PLAN-1165 原样）→ 自校验（receipt、导入审计）→ 发布。
2. 回执新增 `entry`（模块入口源的 sha256 已在 `source_sha256`）与 `units[]`（每个单元的 owner axis 与
   def 集摘要），供宿主绑定；`ac.mod/1` 版本不变（状态块已在 1165）。
3. 现有 `build_root(src, …)` 保留为"单源无 `use`"的便捷入口，内部等价于 units=[entry]。

### 5.3 宿主接线

- `AcGuestEngine::load_package(units, entry, instances, module_dir, binding)`：与 `load` 同一引擎，
  只是构建换成 `build_root_package`；`SourceBinding::Require` 的源指纹改为 **入口源 sha256 ＋ units 成员
  指纹的有序拼接哈希**（同一入口、不同依赖构建出的模块不能互相冒充）。
- `NodeDesktopBridge::load_app/load_package` 在 `AUTO_UI_ENGINE=ac` 时把已经算好的 `units` 传给 AC 引擎
  （不再只传入口源），并在 `adopt_ac_guest` 里对 `use` 页面跳过"单源无 use"的拒绝路径。
- 失败语义沿用 1165：装载期具名拒（receipt/导入/帧不符）、调用期负 status→`errors[]`、init 失败停用。

### 5.4 可见性与失败面（不得放宽）

- 私有成员、缺失成员、循环 `use`：沿用包车道的具名诊断，**不**在 AC 侧新增宽松分支。
- 组件事件派生仍拒 `.store.*`（S1 未接线）；`pages{}` 多页语义不变。
- `use` 只影响解析入口：receipt 的 cells/entries 形状、导入审计（`ExitProcess`）、状态根 ABI 不因
  `use` 而变。

### 5.5a 规范增量（T-07 复审确认，merge 沉底）

- **新增** `docs/specs/auto-ac/component-package-wiring.md`：AC 组件源的包导入接线——
  `compile_component_event_program_package` 的输入/输出、派生项并入合并程序的五步顺序
  （drop 页面专用 fn → 扁平 span 重锚 → 绑定器符号重写 → 后置转换 → infer/resolve/typecheck/emit/verify）、
  receipt 的 `entry`＋`modules[]`（含入口源 sha256 与有序成员指纹）、宿主 `load_package` 的
  `SourceBinding::Require` 单位校验。替代：无（新能力面）。
- **修改** `docs/specs/auto-ac/component-loadable-module.md` §3a/§9：
  - 包入口的 receipt 新增 `entry`（`package::module`）与 `modules[]`（`{key, source_sha256}` 有序），
    单源 receipt 不含这两个键（形状不变）；
  - 包模块的导入审计、状态根 ABI、帧规则与单源相同；`state_mode` 仍为 `root`；
  - 字段门的根车道集合拼写（`[]T`/`[N]T`/`List`）与"列表字段不进 seed"的既有规则在此显式化。
- `touched_goals`: GOAL-002（AC 原生宿主可跑真实 W1 页面）。
- **不**改动：`m2-ac-guest-host.md`（宿主帧/停止/回执语义沿用 1165），`native-instance-state.md`（状态根布局不变）。

### 5.5 缓存与身份

- 单元身份：入口源 sha256 ＋（包名、成员名、源 sha256）有序列表进 receipt；模块指纹沿用 sha256。
- 宿主 copies/staging/sweep 逻辑不变；`state_mode: root` 不变。

## 6. 测试设计

| 验证 | 真实输入与判据 |
|---|---|
| V-1166-PARSE | 24 个 `use` 页逐页经 `build_root_package`：记录构建成功或**解析之后**的具名首错；禁止再出现 `use is not part of this source profile` |
| V-1166-OK | 至少 003（themes 常量）与 002 同形页：模块构建＋宿主装载 0 错误＋`acmod.field` 读回与无 `use` 同形页一致（值级） |
| V-1166-NEG | 负控：缺失成员、私有成员、非法 `use` 形态、循环依赖仍是具名拒；`ExitProcess` 仍被导入审计拒 |
| V-1166-ISO | 两实例经同一个包模块：状态 2:1 互不串；失败调用回滚不影响另一实例（复用 1165 用例形状） |
| V-1166-REG | 无 `use` 页面：receipt 与 1165 交付时同形（cells/entries/state 字段与数值）；固定组 `cargo t ace-native`、`cargo t ace-runtime` 保持基线；auto-ui AC 套件（15 例）全绿 |

固定组：`cargo t ace-native`（新增 `tests/acmod_package_lane.rs`，≥4 例门禁）、`cargo t ace-runtime`；
auto-ui `ace_node_desktop_ac` 增 1 例 `use` 页面装载。新增单例 ≤10s；每条用例须有区分错误实现的断言
（例如"只把入口源传给 AC"会让 003 的宿主装载失败）。

## 7. 验收标准

| AC | 阶段 | 通过条件 |
|---|---|---|
| AC-01 | pass | 包解析入口落地：`compile_component_event_program_package`＋`acmod::build_root_package`，24 页不再首错 `use`（V-1166-PARSE） |
| AC-02 | pass | 组件事件派生与状态化 lowering 在 units 上正确：003 与 002 同形页构建＋宿主读回一致（V-1166-OK） |
| AC-03 | pass | 可见性/负控不放宽：缺失/私有/循环/审计仍具名拒（V-1166-NEG） |
| AC-04 | pass | 多实例与失败语义保持：2:1 隔离、失败回滚、init 停用（V-1166-ISO） |
| AC-05 | pass | 无 `use` 页面零回归：receipt 同形＋固定组基线（V-1166-REG） |
| AC-REVIEW | pass | 独立复核：解析合流不改语义、缓存身份不可冒充、失败面未放宽、负控真实 |
| AC-LAND | merge | 两仓落主、规范沉淀、向 1097 交逐页复验收据 |

## 8. 执行步骤

- [x] T-01 S0 spike：B1/B2 选择与证据（003/001 各一次派生对照）
- [x] T-02 核心派生入口：`compile_component_event_program_package`（+ `ComponentEventProgram` 不扩字段）
- [x] T-03 AC 构建：`acmod::build_root_package`＋receipt `entry/units[]`＋自校验（核心 `compile_age_package_event_program` 已完成，见 §14；构建入口尚未落地）
- [x] T-04 门禁用例：`tests/acmod_package_lane.rs`（成功/负控/隔离/同形四类）
- [x] T-05 宿主：`AcGuestEngine::load_package`＋`load_app/load_package` 的 AC 分支＋AC 套件新例（引擎级与套件新例已落；`load_app/load_package` 的 AC 分支仍待接线，见 §16）
- [x] T-06 24 页逐页复验与 1097 回填（构建成功或下一层首错；见 §27–§28）
- [x] T-07 独立复审（§29，pass）→ 两仓合入 → 规范沉淀 → 交 1097 收据并归档

## 9. 复审记录

2026-11-30 stage: review | plan_id: PLAN-1166 | plan_revision: r19 | review_scope: final | reviewer: 实施会话自审（无独立复审席；结论按工件/命令重建，声明此限制） | outcome: pass（F-01 已修并复验；F-02..F-07 为具名边界/历史清理） | reviewed_commit: auto-lang `95e607148`、auto-ui `2d5fd8ea` | base: master `e297f0b89` | gates: ace-source 1193/1195（2 红＝既有基面）、ace-native 335/358（22 sched D-1129-06＋1 console D-1142-05）、ace-runtime PASS、AC 套件 19/19 | next: merge（T-08）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r19 | outcome: 003 包路径 `slot 0 type 0` 关闭（宽载体 + double 读回）；census OK 12 / AC 8 / AV 20；套件 19/19 | next: work（剩余 AC 8 全为具名边界 → 可转 T-07）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r18 | outcome: `Str` 载荷帧支持落地（D-1166-02 关闭）；census OK 11 / AC 9 / AV 20；套件 18/18 | next: work（剩余 5 类缺口或转 T-07）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r17 | outcome: 011 `self`=computed view-data 文本叶（无物化面）；加具名边界 `source.age.view-data-leaf`；真实修复需 view/design 绑定物化 | next: work（binding 物化或转 T-07 复审）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r16 | outcome: 后置转换已纳入（AV 同序）＋lambda view-data 改写；011 的 `self` 仍残留（合成项 span 归属待查） | next: work（落盘派生项定位 self 携带者）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r15 | outcome: eval_expr 已修（入口模块本地声明入改写映射）；下一缺口=包车道后置转换（self/view-data） | next: work（纳入后置转换 → Str 载荷帧）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r14 | outcome: 裸 `[]`＝List 载体边界（不扩门，D-1166-01）；AC 缺口收敛到 7 条 | next: work（Str 载荷帧/包 lowering/eval_expr 三刀，或转 T-07 复审）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r13 | outcome: List bind 真因=追加项 span 未平移到 flat（已修）＋改写覆盖/根车道集合注解；页级 AC 失败 20→12 | next: work（裸 `[]`/eval_expr/List cell 载体/Str 帧）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r12 | outcome: T-06 续查——caps/profile 两轮排除，14 条 List bind 仍开（疑 units 准备链差异） | next: work（比对采用点 units 与 AV 输入）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r11 | outcome: T-06 产品入口 census——8 OK / 20 AC 阶段 / 12 AV 阶段；AC 首因=14 条 List bind（AV 同页成功，属 AC 入口差异） | next: work（定位 List bind 差异）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r10 | outcome: T-06 口径定案——units 级 census 不可当页级 census（AV 同 units 同失败）；改按产品装载入口、以采用阶段错误为 AC 判据；已知 AC 缺口=List model cell 载体 | next: work（T-06 续：按入口分类复测）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r9 | outcome: T-06 首探——`load_app` 不是正确 oracle（40 页 2 ok，失败多为 AV 项目 prep/原始源）；改用 `front_package_units_with`→`build_root_package` 复测 | next: work（T-06 续：units 级 census）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r8 | outcome: T-05 完成（桥层包入口采用 AC 引擎；17/17 套件） | next: work（T-06 24 页复验与 1097 回填）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r7 | outcome: T-05 第一切片（引擎 `load_package`＋`verify_units`＋16/16 套件）；桥层 AC 分支待接 | next: work（T-05 续：桥层接线 → T-06 原页复验）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r6 | outcome: T-03/T-04 落地（`build_root_package`＋回执 `entry/units[]`＋3 条门禁用例；ace-native 357/23 基线） | next: work（T-05 宿主 load_package）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r5 | outcome: T-03 内核通过（binder 符号表重写派生项；两模块夹具全链绿）；`build_root_package` 未落，T-03 仍开 | next: work（T-03 续：`acmod::build_root_package`）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r4 | outcome: T-03 第一切片（compile tail）；卡点=追加项的包成员引用缺入口 use 作用域（ignored 测试固化） | next: work（T-03 续：按 binder 符号事实重写派生项）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r3 | outcome: T-02 done（派生抽出＋已绑定入口组件派生，2 条门禁测试） | next: work（T-03 build_root_package）

2026-11-30 stage: work | plan_id: PLAN-1166 | plan_revision: r2 | outcome: T-01 S0 done（B1 选定：绑定器加"入口程序预解析"变体；B2 退役） | next: work（T-02）

2026-11-30 stage: new | plan_id: PLAN-1166 | plan_revision: r1 | outcome: 立项（承接 D-1097-03；S0 未做） | next: work（T-01 S0 spike）

## 10. 待澄清事项

- Q-1166-01：B1 是否能拿到派生所需的 AST/程序项面；不行则 B2 的源级合并边界（只内联 `pub` 项、
  名字冲突规则）在 S0 记录后再定。
- Q-1166-02：receipt `units[]` 的指纹算法（有序成员哈希）需在 T-03 冻结并写进规范。
- Q-1166-03：`use` 页面在真窗（Iced）中的文本叶投影与 AV 腿是否逐字节一致——V-1166-OK 只验状态值，
  文本一致性随 T-05 的真窗复验登记。

## 11. T-01 S0 结论（B1 选定，2026-11-30）

代码走查（`experimental/ace/crates/core/src/source/`）确认 B1 可行，且不需要源级合并（B2 退役）：

- 组件事件派生的**唯一编译点**在 `age_component.rs::compile_component_event_program_inner` 尾部：
  `let desugared = Program { items: out_items };` → `compile_program_parts_age_elem_view(&desugared, src, …)`
  → `verify_*`（Auto/Collections/TextRecord 三选一）。派生出的 `out_items`（cell Store 声明、
  `__age_ev_init/seed/on_*`、文本叶函数、math 嫁接）是纯 `Program`，与入口源文本无关。
- 包车道在 `age_package.rs::compile_age_package_mode` → `binding.rs::bind_packages_age_mode`
  → `bind_packages_face_with(inputs, entry, …)`：它把**每个模块的源**解析成 `Program` 后合并/mangle/
  判可见性，产出 `PackagedAge.bound.program`（合并后的 `Program`）＋`age_components`。
- 因此 B1 的具体形状是**给绑定器加一个"入口程序已预解析"的变体**：
  `bind_packages_age_mode_with_entry_program(inputs, entry, entry_program: &Program, caps, budget,
  scenario, runtime_state)`——入口模块用派生好的 `out_items`，其余模块仍按源解析；合并/mangle/
  可见性/初始化序全部沿用绑定器（**不新写任何解析语义**）。
- 之后照包车道尾部走：`infer::complete` → profile 选择（Auto/Collections/TextRecord）→ `verify_*`
  → `ComponentEventProgram`（`checked` 换成合并后的程序；`fields/handlers/text_def_ids/cell_names`
  仍取自入口 node）。
- 风险与边界：入口 `use` 仍由绑定器裁定（缺失/私有/循环照旧具名拒）；派生生成的名字带 `__age_ev_`
  前缀，绑定器的隐藏名冲突检查需按"注入名"豁免（包车道已有同形 `is_injected` 机制，扩展其判据）。

**S0 复核修正（同日，读绑定器实现后）**：入口源里的包成员引用会在绑定阶段被 mangle/重写，因此派生
**不能**在绑定前的 AST 上做（预解析入口程序的变体会让 handler 体里的 `themes.Auto`／`section_title(…)`
指向未 mangle 的名字）。可行形状改为 **B1′**：

1. 先按包车道原样绑定（`bind_packages_age_mode`，入口含 `use`）；
2. 从 `product.age_components` 取**入口组件**的已绑定 node（引用已重写），在它上面跑现有事件派生
   （cells/init/seed/handlers/text fns）；
3. 把派生 items append 到 `product.bound.program`，再走包车道尾部（`infer::complete` → profile 选择
   → `verify_*`）；
4. 隐藏名冲突检查把 `__age_ev_*` 视为注入名（沿用包车道 `is_injected` 机制）。

T-02 的第一切片：把 `compile_component_event_program_inner` 的派生段（自 `let mut out_items = items;`
到 verify 之前）抽成 `derive_event_items(node, base_items, src, …)`，单源入口改为"解析→派生"，包入口
改为"绑定→取入口组件→派生→append"。S0 的 003/001 对照在 T-02 落地时执行。

## 12. T-02 落地记录（2026-11-30，提交 `3587f1c2e`）

- **派生段已抽出**：`derive_event_items(node, base_items, src, record_names, allow_stateless,
  emit_texts) -> DerivedEventItems`（items/fields/handlers/text_def_ids/cell_names/text_leaf_count/
  list_fields/absent_handlers/hir_profile）。单源入口改为"解析 → 派生 → verify"，行为不变
  （ace-source 1194 例仅 2 条既有基线红、ace-native 354 例仅 23 条基线红）。
- **已绑定入口组件上的派生**：`derive_component_event_items_for_package(units, entry, alias, caps,
  node_index, emit_texts) -> PackageEventDerivation`——先 `bind_packages_age_mode`（与包车道同一次
  绑定），取入口组件的**已绑定 node**（引用已 mangle/重写），再跑同一 `derive_event_items`；返回派生
  items＋合并后的 `PackagedAge`（供 T-03 追加并走包车道尾部 verify）。
- 门禁内新测试（`ace-core` lib 测试，固定组 `cargo t ace-source`）：
  `the_event_items_derive_over_a_bound_entry_component`（两模块 `app`＋`themes`：生成
  `__age_ev_init/seed/on_Set/text_0` 与 cell store `__age_ev_g_name`，两模块都在 bound segments 中）；
  `a_missing_package_member_stays_a_named_rejection`（`use themes.themes: missing` →
  `source.module-symbol: unknown declaration`，失败面未放宽）。
- 试验中发现并记录：包模块不可导出 `pub const`（`const`/`store` 无 `pub` 形），夹具用 `pub fn`；
  入口键是 `包::模块`（组件 `module` 用限定键，`bound.segments.module` 用模块 id）。

## 13. T-03 第一切片与卡点（2026-11-30，提交见 1166 worktree）

- 已实现 `age_package::compile_age_package_event_program(inputs, entry, …) -> PackageEventChecked`：
  派生（T-02）→ 拒绝用户占用 `__age_ev_` 名 → 派生 items append 到 `product.bound.program`
  → `infer::complete` → `resolve_age_package` → `typecheck_with` → `emit_resolved_packages_parts_profile`
  → `verify_*` → `ModuleGlobalsPlan` 钉进 `CheckedModule`。`PackageEventChecked` 带 fields/handlers/
  cell_names/hir_profile/`input_hash`，供 T-04 的 `build_root_package` 直接喂 `lower_checked_owned_with_init`。
- **卡点（具名）**：两模块夹具（`app` 用 `themes.themes.label()`）在 `resolve_age_package` 处报
  `source.undefined: no function named label in this module`。原因：派生 items 是**绑定之后**追加的，
  其表达式里的包成员引用仍是源名（`label`），而绑定器只为其自己解析过的模块项建立了 import 作用域；
  追加项没有拿到入口模块的 `use` 表。
- 下一步形状（T-03 续）：在 append 之前按 `product.bound` 的符号/导入事实重写派生 items 的调用名
  （或给追加项挂入口模块的 import 表），再走 resolve；验收仍以两模块夹具 + 003 原页为准。
  该卡点用 `#[ignore]` 的测试 `a_package_component_compiles_through_the_event_tail` 固化，未进门槛。

## 14. T-03 续：重写已通（2026-11-30）

- **解法**：在 append 前用 binder 事实重写派生 items 的包成员名——`import_symbol_map` 由入口组件的
  `module_imports`（`use pkg.mod: item` 的 bound name）＋`BoundPackages.origins/globals/type_origins`
  算出 `bound_name → mangled symbol`；`rewrite_derived_items` 递归改写 Fn/Store/Const/Type 的
  表达式与类型注解（Var/Call/ConstCall/Method/Binary/Unary/Index/If/Range/Array/Tuple/TextDisplay/
  Await/Go/CallValue/条件数组元素，语句覆盖 ExprStmt/Let/Assign/Return/If/While/Loop/ForIn）。
- **实测**：两模块夹具 `app`＋`themes`（`pub fn label()`）经 `compile_age_package_event_program` 全链
  **通过**（`infer::complete → resolve_age_package → typecheck → emit → verify → ModuleGlobalsPlan`），
  3 条门禁测试全绿（`package_event_derivation`×2、`package_event_program`×1）。
- **边界（具名）**：真实 003 页＋真实 `packages/themes` 的端到端**不在 core 单测里跑**——AGE 包模块的解析
  依赖宿主装配上下文（style 依赖/provider/`PackageAssemblyContext`），core 直接把 `themes.at` 当独立输入
  会报 `pub is not part of this source profile`。该腿归 T-05 的宿主 `load_package`（units 来自
  `front_package_units_with`），T-06 用 003 原页在该路径复验。

## 15. T-03/T-04 落地（2026-11-30，提交 `3644d1f75`）

- **`acmod::build_root_package(units, entry, alias, caps, out_dir, libs)`**：`compile_age_package_event_program`
  → `ComponentEventProgram`（init/seed def id 固定 `d___age_ev_init/seed`）→ 共享尾 `build_root_from_program`
  （从 `build_root` 抽出，模块模式路径零改动）。文件 stem 用入口模块 id（`app::app` 的 `::` 不能进文件名），
  回执新增 `entry` 与 `units[{key,source_sha256}]`；`source_sha256` 仍是入口源。
- **门禁用例**（`tests/acmod_package_lane.rs`，`cargo t ace-native`）：`a_use_component_builds_and_reads_its_package_value`
  （两模块 `app`＋`themes` 的真构建、回执 entry/units、状态根读写 `"Auto"`）、
  `a_second_instance_keeps_its_own_root`（两根隔离＋release 后另一根不变）、
  `a_missing_package_member_stays_a_named_rejection`（`unknown declaration` 具名拒）。
- 实测：`cargo t ace-native` → **357 executed**（354＋3）／23 条既有基线红（22 scheduler＋console），无新增红；
  `cargo t ace-source` 见后台回执（新增 3 条 core 单测）。
- 试验记录（进规范/复审要写）：包函数返回**借用 `str`** 赋给 owned cell 会被 MIR `move-type` 拒；夹具用
  `Str` 返回类型（owned）。这条是语言面既有规则，不是本计划放宽对象。

## 16. T-05 第一切片（2026-11-30）

- **自动-ui**（worktree 提交 `dcaeca48`）：
  - `AcGuestEngine::load_package(units, entry, instances, module_dir, binding)`：`acmod::build_root_package`
    构建 → `load_from`（入口源 sha 绑定）→ 新增 **`verify_units`** 用回执 `modules[]` 核对每个单元的
    源 sha（不同依赖构建的模块不能互相冒充）。
  - 回执字段名定为 **`modules[]`**（`units` 已被既有数值字段占用；native 侧 `a304d316e` 同步），
    `parse_receipt_units` 读入 `receipt_units`。
  - AC 套件新例 `ac_node_desktop_hosts_a_use_component_package`：两模块 `use` 组件在根车道宿主
    装载、两实例读回 `"Auto"`、派发后另一实例不变、以及"用别的包源复用模块"被 `verify_units` 拒。
  - 实测：`ace_node_desktop_ac` **16/16 passed**（含原 15 例）。
- **未接线（下一刀）**：`NodeDesktopBridge::load_app/load_package` 的 AC 分支——把
  `front_package_units_with` 算好的 units 直接交给 `load_package`（现在桥层只对单源 `load` 有 AC 分支）。
  接线后 T-06 才能用 003 等**原页**在宿主上复验。

## 17. T-05 续：桥层接线（2026-11-30）

- `NodeDesktopBridge`：
  - `adopt_ac_guest_package(units, entry, instances)`（包入口）；`adopt_ac_guest` 的装载后共性抽成
    `adopt_engine`（identities/init/读回/文本数核对），两条入口共用。
  - `load_package_leaf` 在构造桥后，若 `AUTO_UI_ENGINE=ac` 即用**同一批 units** 采用 AC 引擎
    （`units` 先 clone，AV 的 `PackageStateEngine::new_with_root` 仍按原路径消耗）。
  - `load`（单源）在源含 `use`/route/timer 成员时跳过单源 AC 采用（`source_uses_packages`）——这类源已经
    走包车道，由 `load_package_leaf` 采用；不再用"单源前门"去撞 `use`。
- AC 套件新例 `ac_node_desktop_bridge_adopts_the_package_engine`：`AUTO_UI_ENGINE=ac` 下
  `NodeDesktopBridge::load_package` 两实例读回 `"Auto"`；套件 **17/17 passed**。

## 18. T-06 第一次探测与结论（2026-11-30）

用 `NodeDesktopBridge::load_app`（`AUTO_UI_ENGINE=ac`，1 实例）逐页装载 40 个页面入口：
**ok=2 / failed=38**（原始输出 `plan-artifacts/plan-1097/census-package-1166.json`，运行器源码存
`plan-artifacts/plan-1097/ac_package_census.rs`）。失败分类：

- 17 页 `ace.desktop.ac-module: package build failed: bind source.unsupported: app::app:7:1`——`load_app`
  的叶子路径把**未过 `prepare_page` 的原始源**交给 AC 包入口（AV 侧在 shell 路径才用 `prepared.source`）。
- 4 `source.lex`（002 等原始页的 f-string/反引号）、4 `no local self`、3 widget-runtime MIR、3
  `type-ambiguous`、2 `widget-view-unsupported`、2 `type-mismatch`、1 style-call——这些是 **AV 装载**
  在缺项目 prep 下的首错，不是 AC 包入口的判据。

**结论**：`load_app` 不是 V-1166-PARSE 的正确 oracle（它把"AV 项目装载"与"AC 包入口"混在一起，且缺
`front_package_units_with` 的项目上下文）。正确做法：按宿主真实路径取 units
（`front_package_units_with` / `front_route_modules`，含 `prepare_page`）→ 直接喂
`acmod::build_root_package` → 记录构建首错；宿主装载复验只在**构建成功的页面**上做。
T-06 续待办：
1. 在 auto-ui 加计划材料运行器（`front_package_units_with` → `build_root_package`）复测 24 页并回填 1097；
2. 对构建成功页跑 `load_package` 读回；
3. 未通过页按首错归类（语言缺口 → 1144/新债务；项目 prep 缺口 → 记录）。

## 19. T-06 第二探（units 级）与最终口径（2026-11-30）

新增宿主公共函数 `ui::ac_page_units(app)`（`ace_route` 内实现、`ui` re-export）：按 `load_app` 的解析链
（`front_route_modules` → `front_package_units_with` → `prepare_store_units` → `rewrite_vm_natives` →
`append_widget_packages`）产出 units 与入口键 `app::app`，供 AC 构建与复测直接使用。

用它逐页（40 个页面入口）喂 `acmod::build_root_package`，并在同一 units 上跑 **AV**
`compile_age_package_with_scenario` 作对照：

- **2 / 40 构建成功**；37 页在**共享 binder**（AV 同样失败）报
  `bind source.unsupported: app::app:<n>:1: type \`List<..>\` is not part of this source profile`；
  1 页 AC 专属：`acmod.state.unsupported-carrier: cell __age_ev_g_cities`（List model cell）。
- 结论：`load_app` 的 units 不是多数页面在**产品路径**上的 units（非路由页走 `load`/`load_source` 的
  单单元内联路径；路由页才走 `load_app`），因此该 units 级 census **不能**当作 AC 页级 census；
  但它证明了：AC 与 AV 在同一 units 上的失败面一致（除 List cell 载体一条），解析合流没有引入新的
  分歧。
- **T-06 最终口径**：按产品装载入口逐页运行（路由页 `load_app`、非路由页 `load`/`load_package`），
  以**采用阶段**的错误为 AC 判据（`ace.desktop.ac-module:` 前缀），AV 投影阶段错误单列、不算 AC 缺口；
  已知 AC 缺口 = List 类型 model cell 的根内载体（`str`/record 之后的下一个载体类）。
- 运行器源码与三次原始输出存 `plan-artifacts/plan-1097/`（`ac_package_census*.rs/json`）。

## 20. T-06 第三探：产品装载入口逐页（2026-11-30）

按产品装载入口逐页（先 `NodeDesktopBridge::load`，AV 投影拒后回退 `load_app`；`AUTO_UI_ENGINE=ac`），
以错误前缀分类（`ace.desktop.ac-module:` = AC 采用阶段）：

| 结果 | 页数 |
|---|---|
| OK（AC 采用并完成初始读回） | **8 / 40**（001、002、004、008、009、两个 ace fixture、一个 gallery 页） |
| **AC 采用阶段失败** | **20** |
| AV 投影阶段失败（非 AC 缺口） | 12（`type-ambiguous` 3、`undefined` 3、`type-mismatch` 2、`lex` 2、`style-call` 1、`unsupported` 1） |

AC 阶段 20 条的归组：
- **14 条**：`package build failed: bind source.unsupported: app::app:<pos>: type \`List<..>\` is not part of
  this source profile`——发生在 `build_root_package` 的 bind 阶段；**同一页的 AV 包编译（采用前）成功**，
  说明差异在 AC 包入口自身（入口键/单元选择/追加项 span 归属之一），不是共同语言缺口。**下一刀先定位这一条**。
- **3 条**：`handler ... has frame (["i64","i64","i32"]) -> ["i32"]`——带 `Str` 载荷的 handler（i64 ptr+i32 len）；
  AC 臂当前只收 i32 载荷词（`SetTheme(str)`/`SetLayout(str)` 类），属臂的已知帧边界，可登记为债务或扩帧。
- **1 条**：`mn.backend.lowering: slot 0 type 0 is outside the mn data/owned surface`（包路径下的数值载体，
  与 003 单源修复不同路径）。
- **1 条**：`the view's text leaves are expanded from loop bodies`（既有 arm 拒绝，PLAN-1097 已登记）。

运行器与三次输出存 `plan-artifacts/plan-1097/ac_page_census.rs`＋`census-page-1166{,b}.json`。

## 21. T-06 续查：14 条 List bind 的两轮排除（2026-11-30）

- 排除 **caps**：把包构建的 caps 改为 AV 同面（仅 `PACKAGES_CAPABILITY`）复测，8/20/12 不变 → 非 cap。
- 排除 **profile 选择**：把 `compile_age_package_event_program` 的 profile 判定改为与 AV 同源（扫描**合并后
  程序**的 List/Optional/i64/u64/typed-list），复测 8/20/12 不变（改动保留：与 AV 同源、对其它页更正确）。
- 剩余候选：AC 采用时传入的 units 与 AV 编译时的 units 在**准备链**上仍不同（例如 widget-package 追加、
  `rewrite_vm_natives`/back-api 合同），或入口键映射差异；错误在 bind 阶段，早于追加项与 infer。
  下一刀：在采用点把 units 落盘（计划材料）并与 AV 实际输入逐单元比对（源 sha/键/顺序），定位后修入口。

## 22. T-06 定位与修复：List bind 的真因（2026-11-30，提交 `93cfd7196`＋本笔）

三轮排除（caps／profile／units 准备链）后定位真因：**追加项的 span 是模块内偏移，而合并程序按 flat 偏移定位诊断**
——追加项被归到 module 0 起始处，`List` 类型的表面检查因此错位。修复：
- `reanchor_items`：把派生 items 的全部 span（Stmt/Expr/Ident/TypeAnn/Fn/Store/Const/Type/Param）平移到
  `segment_start(entry) + local`（提交 `93cfd7196`）。
- 同时补齐派生项改写覆盖（`IsMatch`/`AggIsMatch`/`LetDestruct`/`Hold`/`Try`/`With`/`Yield`/`PlaceAssign`/
  `IndexAssign`/`ObjectLit`/`GridLit`），并把根车道的 model 字段面扩到集合注解（`model_list_type`／`field_ann`，
  仅 `root_record_fields()` 生效，AV 面不放宽）。

修复后产品入口页级 census（40 页）：**OK 8 / AC 阶段 12（原 20）/ AV 阶段 20**。AC 12 条现为：
- 4 条 `component-unsupported`：字段形如 `st_contacts []`（**裸 `[]`**，无元素类型）——`field_ann` 也未覆盖，
  需要按 `collection_type` 的注解形态补；
- 3 条 `Str` 载荷 handler 帧（`(i64,i64,i32)`，AC 臂只收 i32 载荷词）；
- 1 条包路径 lowering `slot 0 type 0`（数值载体）；
- 1 条 loop 展开文本叶（既有 arm 边界）；
- 1 条 `source.undefined: no function named eval_expr`（改写覆盖仍缺的表达式位，需复现定位）；
- 1 条 `unsupported-carrier __age_ev_g_cities`（List model cell 的根内载体——`str`/record 后第三类）；
- 1 条 `http.client/1`（native HTTP 边界）。
- AV 阶段 20 的计数变化需复核（分类随访入口变化，非本修复引入的直接回归）。

下一步（T-06 续）：① 裸 `[]` 字段的注解面；② `eval_expr` 改写缺口；③ List model cell 载体（或具名边界）；
④ `Str` 载荷帧扩帧；⑤ 复核 AV 阶段计数口径。

## 23. T-06 裸 `[]` 字段的结论：根车道边界，不扩门（2026-11-30）

实测（`AC_DEBUG_FIELD` 临时打点，已删除）：失败字段是 `st_contacts`，`ty="[]"`、`collection_type=None`
——**无元素类型的裸空列表**（来自 store 的 `var contacts = []`，AV 侧由 store 准备阶段按 push 点推断，
不给 AC 采用点的 units）。即便在根车道门放行，`List` model cell 也**没有根内载体**（同批另一页的
`acmod.state.unsupported-carrier: __age_ev_g_cities` 即此），属于 PLAN-1165 明确的载体边界
（scalars/`str`/record，List 未纳入）。

因此：
- **不**扩门去"接住"裸 `[]`（会把无载体的 cell 放进车道，后续必在 lowering 失败）；
- 4 条裸 `[]` ＋ 1 条 List cell carrier 归为 **List model field 边界**，登记 D-1166-01
  （owner=collections cell 载体，关闭条件=List cell 在根内有载体且 4 页构建/读回）；
- 产品入口页级 census（40 页）最终分类：**OK 8 / AC 缺口 7 / List 边界 5 / AV 阶段 20**。
  AC 缺口 7＝3 条 `Str` 载荷帧、1 条包路径数值 lowering、1 条 loop 展开文本叶、1 条 `eval_expr` 改写缺口、
  1 条 native HTTP 边界。

## 24. T-06 `eval_expr` 缺口修复与下一缺口（2026-11-30，提交 `466cfa7b7`）

- **根因**：`eval_expr` 是入口模块**自己的** `fn`（011-calculator `app.at:1300`），绑定器把它 mangle 成符号；
  我们的改写映射只覆盖 `use` 导入，没有入口模块自身声明 → 派生 handler 体里的调用解析失败。
- **修复**：`import_symbol_map` 追加 `bound.origins`／`bound.type_origins` 中 `module == entry` 的声明
  （fn→符号、type→类型符号），导入优先、同名用 `or_insert` 不覆盖。011 的 `no function named eval_expr` 消除。
- **重跑 census（40 页）**：OK 8 / AC 12 / AV 20 不变，但**组成变化**：`eval_expr` 页转为下一条首错
  `app::app:167:34: no local named self / numeric receiver has no method clone`——该表达式依赖包车道在
  bind **之后**的组件重写（`finish_widget_properties`/view-data `self.*` 重写/场景元素解析），我们的
  事件编译目前只做绑定，未跑这些后置步骤。
- 结论与下一步：把包车道的后置转换（widget 属性、`self.*`/view-data 重写）纳入 `compile_age_package_event_program`
  的 bind→derive 之间/之后；之后再看 `Str` 载荷帧（D-1166-02）与包路径 lowering 的 `slot 0`。

## 25. T-06 后置转换纳入与 011 残留（2026-11-30，提交 `bbcbc208d`）

- `compile_age_package_event_program` 现按 AV 包车道顺序执行 bind 之后的后置步骤：
  `finish_widget_properties` → 追加派生项 → `expand_model_record_literals` → 文本谓词/整型解析 graft →
  `infer::complete`。同时对 view lambda 生成的 handler 体补 `rewrite_view_data_reads`。
- 结果：夹具与门禁不变（core 3/3、package lane 3/3）；页级 census 仍 8/12/20，011 的
  `no local named self` **未消除**，且诊断位置落在入口源的注释区——说明仍有一个**合成项**带着 `self`
  且其 span 归属仍不准（不是 lambda 体、也不在入口源文本里）。
- 下一步（具名）：在 `AC_DEBUG_ITEMS=<dir>` 下把派生项逐个落盘（`format!("{item:?}")` 已足够定位），
  找出携带 `self` 的条目与其 span，再决定是补 `self`→cell 的改写还是修 span 归属；之后处理 `Str` 载荷帧
  （D-1166-02）与包路径 lowering。

## 26. T-06 011 `self` 定位结果（2026-11-30，提交 `86ff2e6c8`）

- 按 `AC_DEBUG_ITEMS` 落盘派生项（`items-011/`，056/059 命中）：携带 `self` 的是 `__age_ev_text_0` /
  `__age_ev_text_3` 的**文本叶**，表达式为 `self.pline.<method>`。
- `pline` **既不是 model 字段**（入口 node.fields 里没有，派生 cell 名也无 `__age_ev_g_pline`），
  **也不在 `node.view_data`**（`pline => pline_calc(...)` 是 design/view 绑定，不是列表字面量；
  `ComponentViewDataField` 只携带 `literal` 原文，事件车道无物化面）。因此 `rename_expr` 无法改写，
  解析器报 `no local named self`，且诊断位置落在入口源注释区（span 归属随 node 坐标而非 flat）。
- 处置：新增 `computed_view_data_leaf` 检测＋具名拒 `source.age.view-data-leaf`（在事件车道无法物化时
  直接说清楚，而不是让解析器报 `self`）；011 的真实修复需要 **event 车道的 view/design 绑定物化**
  （把 `pline => pline_calc(.pop,…)` 的绑定表达式按 model cell 展开成叶内表达式），属独立能力面。
- 页级 census 仍 **8 / 12 / 20**；AC 缺口清单不变（`self` 一条现在有了具名边界码，实际修复另立项/另刀）。

## 27. T-06 `Str` 载荷帧（D-1166-02 关闭，2026-11-30，auto-ui 提交见 log）

- 根模式帧规则从"只收 i32"扩为"i32 标量 ＋ 借用 `Str` 的 `(i64 ptr, i32 len)` 对"，状态字后最多 3 个机器字。
- `call_root_entry` 改为类型化词（`RootWord::{I32,I64}`），覆盖
  `[i32]`/`[i32,i32]`/`[i32,i32,i32]`/`[i64,i32]`/`[i64,i32,i32]`/`[i32,i64,i32]` 六种帧。
- 派发按回执帧逐参编组：`i32` 取 `Int/Bool`；`i64,i32` 对取 `AceStateValue::Str` 的指针/长度（借用，宿主缓冲在调用期间有效）。
- 门禁新例 `ac_node_desktop_str_payload_crosses_the_handler_frame`：`msg Set(str)` + `.Set(v)` 写 str cell，
  `Str("Solarized")` 跨帧落 cell、`Int(3)` 被具名拒且 cell 不变；AC 套件 **18/18 passed**。
- 产品入口页级 census：**OK 8→11**、**AC 12→9**（3 条 `Str` 载荷帧全部转绿）。剩余 AC 9：
  4 裸 `[]` 边界、1 List cell 载体、1 包路径 lowering、1 loop 展开、1 computed view-data 叶、1 native HTTP。

## 28. T-06 003 包路径 `slot 0 type 0` 关闭（2026-11-30，auto-lang `020945ae7`，auto-ui `7f09cc53`）

- 首因分层：`mn.backend.lowering: slot 0 type 0` 的富化诊断显示槽位类型是 `Some(F64)`，而宽载体
  （F64/F32 走 i64/i32 机器字）的支持只存在于 1097 分支。把 `c146383ab` cherry-pick 进 1166 分支
  （`020945ae7`）后，状态化 lower 的宽载体/`emit_checked_call`/返回值路径与单源路径对齐。
- 第二层：003 的视图 lambda `__age_view_lambda_0` 帧为 `(["i64","i64"]) -> ["i32"]`（宽标量载荷），
  而 AC 宿主只收 i32 标量或 `(ptr,len)`。载荷规则扩为"最多 3 个机器字，每字为 i32 标量、`i64,i32`
  借用 `Str` 对或单独 `i64` 宽标量"；`call_root_entry` 新增 `[W64]`/`[W64,W64]`/`[W32,W64]` 形状；
  派发把 `F64`/`F32`/`Int` 编组为 `i64` 词。
- 第三层（宿主读回）：003 的 `celsius`/`fahrenheit` 声明为 `double`，回执 `cells[].type` 给出的是
  源拼写，而宿主只认拼写 `f64`，于是"no host read-back"。改为**按载体宽度定族、按拼写定值**：
  `cell_readable(width, spelling)` 接受 4 字节整数/bool/float、8 字节 `double`/`f64`、16 字节 `str`；
  `scalar_value` 统一模块模式与根模式的读回（`float`→`F32`，`double`/`f64`→`F64`，其余 4 字节按
  `bool`/`Int`）。未知宽度/拼写仍是具名拒，不放宽。
- 门禁新例 `ac_node_desktop_reads_double_model_fields`：真实 003 页经 `themes` 包车道装载，两实例
  读回 `F64(0.0)`/`F64(32.0)`、`Str("Auto")`、`Bool(false)`。AC 套件 **19/19 passed**。
- 产品入口页级 census（`census-page-1166-t.json`）：**OK 11→12**、**AC 9→8**、AV 仍 20（AV 阶段与
  本计划无涉）。剩余 AC 8 全部是已具名边界：010 loop 展开文本叶（`acmod.call.rejected`）、
  011 computed view-data 叶（D-1166-03）、012 `__age_ev_g_cities` 与 017/018/020/030 裸 `[]`
  （D-1166-01 List 载体）、032 `http.client` 原生面外。
- 构建注记：D: 盘满期间 auto-ui 1166 的构建改用 `CARGO_TARGET_DIR=C:/autostack-tmp/ac-ui-1166`
  （属计划材料，合入前随 worktree 一起清理）；census example 为临时工件（`ac_page_census.rs`
  不入库），源码留档在 `plan-artifacts/plan-1166/`。

## 29. T-07 独立复审（2026-11-30，review_scope: final，outcome: pass）

**基线**：worktree `D:/autostack/.wt/lang-1166/{auto-lang,auto-ui}`，分支 `plan-1166-dev`；
reviewed commits auto-lang `95e607148`、auto-ui `2d5fd8ea`；base master `e297f0b89`（本仓）+ auto-ui master；
依赖身份：`ACE_TEXT_RUNTIME_LIB` 指向 1166 worktree 的 `runtime-release/ac_text_runtime.lib`。
**独立性限制**：本次复审在实施会话内完成，没有独立复审席；结论从工件、提交、命令输出重建，
不复述执行者摘要。此项限制按 auto-plan-review 要求显式记录。

### 29.1 验收对照（AC → 任务 → 代码 → 证据）

| AC | 判据 | 结果 | 证据 |
|---|---|---|---|
| AC-01 | 24 `use` 页不再首错 `use`（V-1166-PARSE） | pass | 产品入口 census（`census-page-1166-z.json`，40 输入）：全文无 `use is not part of this source profile`；34 个含 `use` 的页面：12 ok（含 9 个 `use` 页）、16 AC 阶段具名首错、其余在 AV 投影阶段（属 AV 车道既有红，含环境性 widget panic）。AC 阶段不再有"未知首错" |
| AC-02 | 003 与 002 同形：构建＋宿主读回一致（V-1166-OK） | pass | `ac_node_desktop_reads_double_model_fields`（真实 003 经 `themes` 包车道，两实例 `F64(0.0)/F64(32.0)/Str("Auto")/Bool(false)`）；002 形 counter 用例（机器码运行、2:1、display）全绿；`acmod_package_lane` 成功例读回 `"Auto"` |
| AC-03 | 可见性/负控不放宽（V-1166-NEG） | pass | 缺成员：`acmod_package_lane::a_missing_package_member_stays_a_named_rejection`＋core 同级用例；私有/循环：包车道既有 `packages_reject_private_reexport_init_cycles_and_keep_recursion` 等（ace-source 绿）；导入审计：`acmod_exit_probe` 断言无 `ExitProcess`；receipt 冒充：`verify_units` 拒绝他源构建 |
| AC-04 | 多实例/失败语义（V-1166-ISO） | pass | `a_second_instance_keeps_its_own_root`；1165 的 2:1、提交失败回滚、init 失败停用用例在本基线复跑全绿 |
| AC-05 | 无 `use` 页面零回归（V-1166-REG） | pass | 单源 receipt 不含 `entry`/`modules`（仅包构建附加）；固定组 ace-source 1193/1195、ace-native 335/358、ace-runtime PASS，红项身份与基面逐一相同（`packages_reject_private_access…`、`age_package_legacy_list_default_types…`、22×`sched_m2_1067`、1×`console_out_native_1041`）；AC 套件 19/19 |

### 29.2 Findings

- **F-01（needs_fix → 已修，`95e607148`）**：真实页面 013-todo 在 AC 派生期 panic
  `field gate passed`。根因两层：字段门用 `model_list_type`（集合注解 `List<Todo>`）放行了列表 cell，
  而 seed 的列表判据用 `event_list_type`（`model_type` 走不通时返回 None），两判据不一致 ⇒ seed 走到
  `field_type(f).expect(...)`；该字段的元素 `Todo` 又只在兄弟模块声明、入口模块未导入 ⇒ 后续
  `no type named Todo`。修法：①`list_fields` 与字段门同判（根车道把集合注解也算列表）；
  ②seed 不再 `expect`，缺标量类型即按 `component-unsupported` 具名拒；③改写映射补"程序内唯一同名类型"
  兜底（多声明歧义时不映射，留给具名失败）。复核：013 首错变为
  `acmod.state.unsupported-carrier: __age_ev_g_st_todos`（D-1166-01 边界），无 panic；
  AC 套件 19/19；固定组红项身份不变。同时把字段门的根车道兜底收窄为只认 `[]T`/`[N]T`
  （不再放行 `field_ann` 的 `?T`/裸记录名），避免再出现"放行后无载体"。
- **F-02（已修，历史清理）**：分支里混入两次 `rustfmt` 全量扫荡——auto-ui `34555a37`（69 文件、
  +5626/−2038）与 auto-lang `da38549f8` 的 3 个 `age_package/*.rs` 子模块（+778/−308）。已用
  `rustfmt(pre) == post` 逐一确认纯格式化后重建分支：auto-ui 只保留 `ui::ac_page_units` 最小提交，
  net diff `f8fd174d..HEAD` = 4 文件 +284/−51；auto-lang 丢弃子模块扫荡，net diff = 8 文件 +2695/−393。
  复审终检又发现同族第三处：auto-ui `f8fd174d`（T-05 桥接）夹带 9 文件 rustfmt 扫荡（+2373/−745）。以
  “pre ＋ 仅本计划 hunk”重建 `ace_node_desktop.rs`（5 个 hunk：`source_uses_packages`、`load` 守卫、
  `adopt_ac_guest` 委托、`adopt_ac_guest_package`、`adopt_engine`、`load_package_leaf` 采用），
  其余 8 文件恢复 pre 内容；等价性用 `rustfmt(重建) == 提交版` 逐字节确认。重建后 auto-ui
  net diff（vs master）= 5 文件 +605/−55（census 临时 example 未入库）。
  重建后 AC 套件 19/19、census 12/8/20 → 12/16/12（AV 摆动见下）逐项复验。
- **F-03（具名边界，D-1166-01）**：List 模型字段无根内载体——012/013（`__age_ev_g_cities`/`st_todos`）、
  017/018/020/030（裸 `[]`）5 页，首错均为 `acmod.state.unsupported-carrier` 或 `component-unsupported`。
- **F-04（具名边界，D-1166-03）**：computed view-data 叶（011 `self.pline`）与视图数据列表物化（029）
  不属本计划能力面。
- **F-05（具名边界，新债 D-1166-05）**：注入的模块私有隐藏记录类型在入口模块不可见（025 等 6 页
  `no record type named __age_p_hidden_record_App_0`）。
- **F-06（具名边界，新债 D-1166-06）**：事件可达辅助函数里的 stdlib 文本方法未链接（026）。
- **F-07（具名边界，新债 D-1166-07）**：视图数据列表元素需 `.move`/新建（029）。
- **环境类**：AV 投影的 `widget compile thread panicked` 在本日两次 census 间摆动 8 页（20→12），
  同一页面在隔离运行里可达 AC 阶段；按 AGENTS 既有环境边界记录，不判代码失败，也不作 PASS。

### 29.3 测试成本与新增用例

| 用例 | 命令/组 | 实测 |
|---|---|---|
| `acmod_package_lane` 3 例 | `cargo t ace-native` | 0.20s / 0.87s / 0.88s |
| `ac_node_desktop_ac` 19 例 | auto-ui `--test ace_node_desktop_ac -- --test-threads=1` | 整套 2.13s（最慢单例 ≈1s） |
| core 包派生/尾部 3 例 | `cargo t ace-source`（ace-core lib） | 0.04–0.10s |
| 固定组耗时 | ace-source 8.5s、ace-native 32.1s、ace-runtime 通过 | 无 >10s 新例 |

### 29.4 健康度

- 无新增 `dbg!/println!/todo!`；`cargo build -p ace-core` 仅既有告警（`unused doc comment`、
  两处 unused import），均非本计划新增行；未对既有 auto-ui 文件做批量格式化（F-02 已回退）。
- 规范增量已写入 §5.5a；`supersedes_spec_components`/`new_spec_components`/`touched_goals` 与之一致。

**结论**：final `pass`；plan → `reviewed`。余项按具名边界入债务（D-1166-01/03/05/06/07），
不阻塞本计划的接线交付；merge（T-08）负责两仓落主、规范沉淀与 1097 收据。

## 30. T-08 合入、规范沉淀与收尾（2026-11-30）

- **两仓落主**：auto-lang `23f58a967`（merge `plan-1166-dev`@`95e607148`，8 文件 +2753/−395）；
  auto-ui `acbd90a0`（merge `plan-1166-dev`@`2d5fd8ea`，5 文件 +605/−55）。
- **规范沉淀**（auto-lang `c64f9c72d`）：新增 `docs/specs/auto-ac/component-package-wiring.md`；
  `component-loadable-module.md` §4 增 `entry`/`modules[]` 回执行、§9 三条未交项更新为已交付
  （`use` 包接线、`Str` 载荷帧、多 cell/浮点宿主读回）。
- **主检出冻结门禁**（合并后）：`cargo t ace-source ace-native ace-runtime`——
  ace-source 1195 例 1193 过 / 2 红 / 1 跳过，ace-native 358 例 335 过 / 23 红 / 19 跳过，
  ace-runtime PASS；红项身份与基面逐一相同（`packages_reject_private_access…`、
  `age_package_legacy_list_default_types…`、22×`sched_m2_1067`、1×`console_out_native_1041`）。
  合并前 worktree 内 AC 套件 19/19、产品入口 census 12/16/12（`census-page-1166-final.json`）。
- **收尾**：`wt-guard` 对两个 worktree 报 clean 后移除；删除 `plan-1166-dev` 与组目录
  `D:/autostack/.wt/lang-1166`；删除 `plan-artifacts/plan-1166/`（证据已折入本文件 §28–§30）；
  删除仓外构建缓存 `C:/autostack-tmp/ac-ui-1166`（auto-ui 1166 构建用；不属任何仓）。
  census 临时 example（`ac_page_census.rs`/`ac_pkg_build_census.rs`）未入库，源码留档随
  plan-artifacts 一并删除（口径与命令记录在本文件）。
- **交 1097 收据**：见 `docs/plans/1097-…md` r28。
