# ACE 完整模块包与公共类型绑定

> PLAN-960；实现位于 `experimental/ace/crates/core/src/source/packages/`、
> `core/src/source/cst/frontdoor.rs`（packages 前门）、`source-query/src/modules/{packages,packages_store}.rs`、
> `av/src/modules/packages.rs`、`a2x-store/src/modules/packages.rs`、`av-core`（MIR 全局 cell）、
> `lowering/hir_adapter.rs`（访问器降级）。本文件只记录**已验证**的支持、接口、拒绝与边界；
> 未列入的能力不视为已支持。950 有限模块（`ac.source.modules.scalar/v1`）面与行为逐字节不变。

## 支持入口与身份

`ac.source.modules.packages/v1` 是显式源码能力，消费 `auto-source.at` 的 `packages-modules`
裁剪（= scalar-modules 全表面 + text/record 表面 + 模块项）。编译域为 TextRecord；与
`ac.source.modules.scalar/v1` 不得同时携带（`source.module-capability`）。模板能力共存不再
结构性互斥，但模板构造在绑定层具名拒绝 `source.module-templates`（PLAN-963 闭合）。

宿主以包闭包供图：`PackageModuleInput{package, version, id, source}`（包名 `[a-z][a-z0-9_-]*`，
版本非空 `[A-Za-z0-9.+_-]`，模块 id 为标识符）；Core 不做文件系统/包发现。图身份
`input_hash = sha256("source-module-binding/2:{len}:{entry}\n" + 按 `pkg::mod` 排序的
"{plen}:{pkg}:{vlen}:{version}:{mlen}:{mod}:{sha256(source)}\n")`——输入顺序/宿主重定位不改身份，
版本不同即不同身份（V-05）。entry 以 `pkg::mod` 键给出。

## 表面与可见性

模块项：`pub fn`/`fn`、`pub type`/`type`（字段 + static/view 方法，消费既有 record 表面）、
`pub const NAME T = expr`/`const`（不可变全局）、`var NAME T = expr`（模块私有 store，无 `pub` 形）、
`use mod.item [as x]`/`use pkg.mod.item [as x]`（2 段=本包，3 段=跨包，>3 段 `source.module-path`）、
`pub use …`（重导出，别名进入本模块公共面）。导入须先于声明（`source.module-import-order`）；
同名绑定重复 `source.module-duplicate-import`；fn/type/const/store/导入共享模块命名空间
（`source.module-duplicate-declaration`）。

限定引用沿 record 面的点后缀投影：`mod.item(...)`/`pkg.mod.item(...)` 为跨模块调用，
`mod.CONST`/`pkg.mod.CONST` 为常量读取；局部名与类型名遮蔽同名模块。跨模块访问须目标公共
（`source.module-private`）；重导出链逐段解析，私有目标 `source.module-reexport-private`（V-02），
链环 `source.module-reexport-cycle`。store 永不可导入/导出。常量不可赋值
（`source.module-const-assign`）；store 路径赋值不在本面（`source.module-store-path`）。
函数值/间接调用/闭包/集合/CT 构造具名拒绝并指向 962/964/966。

符号：fn/global/type 分别 `p{plen}_{pkg}m{mlen}_{mod}_{name}`/`g…`/`t…`（包名 `-`→`_`，长度前缀
无歧义），entry 模块 `main` 保持 `main`；两个包的同名私有符号互不可见（V-01）。

## 声明图与初始化

use/重导出边构成模块图，须无环（`source.module-cycle`）；**函数调用不构成模块边**，跨模块互递归合法。
const/store 的初始化值在运行期求值：绑定器把读写改写为 `module.global.get/set:<sym>` 访问器调用
（set 产 i32 0，绑定到合成 `let __setN`），每个含全局的模块合成 init 函数 `i{plen}_{pkg}m{mlen}_{mod}`，
按**值初始化依赖的传递闭包**（直接读 + 被调函数的读）拓扑排序；环具名
`source.module-init-cycle` 并列出成员（V-06）。模块 init 序由全局 topo 的最晚依赖决定；单模块
无法作为整体初始化时拒绝 `source.module-init-order`。

执行语义（AV 已验证，mn/a2x 全局 cell 见边界）：MIR `MirGlobal` cell 表 + `GlobalGet/GlobalSet`
（opcode 0x36/0x37）；`ProgramSnapshot::link_with_globals` 建程序级 cell 并按序登记 init；每代
恰好初始化一次（diamond 依赖共享同一 cell），任一 init 失败重置全部 cell、不标记已初始化、
运行报错——不发布半状态。cell 值与 init 状态属运行代，从不持久化。

## 消费者与恢复

- AV：`PackageAvTarget::cold/cold_with_entry/run_value`——i32 入口返回 `Value::I32`，Str 入口
  返回 `Value::StrView`；`global_cells()` 仅供观察。
- Rust/C：`PackageA2xTarget<P: TargetProvider>`（record-text 族 AXR2/AXC2），`cold` 发射片段并
  装配文件集，`receipt` 写根 `a2x-source-packages/1`，`restore` 核 schema/source/backend/caps/
  target_inputs/声明集/required 边后仅重装配（lower/print 计数 0）。片段名限自由函数（类型方法
  片段为具名后继）。
- native/mn：沿 `MnDriver::build_checked(checked, "d_main", …)` owned 臂，`ac_start` 以退出码
  转发入口 i32。
- 根：`PackageStore` `source-packages-root/1` 记录 binding/grammar/entry/caps/input_hash、
  各单元 (pkg, version, mod, sha256, source) 与消费者收据（required 边）；根不含 cell 值或宿主
  地址。恢复核收据 digest，经同一前门/绑定/编译重建并要求 `input_hash` 相等；篡改收据与外来
  产品均拒绝。
- 944 装配：`Manifest` 接纳 `ac.source.modules.packages/v1` profile 与 `ace-native/modules/1`、
  `ace-a2x-c/modules/1` producer。

## 验证责任与边界

永久入口：core `source::packages`（语法 2 + 绑定 3）、source-query `modules::packages`（2）与
`modules::packages_store`（1）、av `modules::packages`（2：store 隔离/diamond once/无半态/Str）、
`av::conformance::module_packages_960`（四端 Str 冷运行+恢复、V-01..V-06、白名单；Windows x64）。
固定组：`cargo t ace-source ace-semantics ace-artifacts ace-av ace-a2x`。

具名边界（非静默回退）：934 事实页 `PortableTy` 仅标量，本面直接跑同一 resolver，增量仅绑定账本
（D-960-1）；mn 全局 cell 具名拒（D-960-2）；a2x 全局 cell 发射与类型方法片段为后继；恢复首刀重
投影+重编译（无 solver 复用）。其他平台/资源/标准库族不据此声明支持。

## 普通 Auto AV 工程（PLAN-1085）

`compile_package_product_auto` 使用公共 CST、包图绑定与普通 Auto 类型检查进入 `av.closures/1`。项目文件集按原虚拟路径和内容校验。初始化合成到包图并全链重新准入每个 ABC 单元。链接时，单元中的全局读、写、取出按 ordinal 与 producer 类型表重新匹配。`av.globals.take/1` 标记可移动 cell 的新指令准入。每代全局状态在内存持有，包根包含源身份和编译 profile，冷恢复沿同一前门而得到新代。初始化失败释放已取得的 owned 值，同代重试重新执行初始化。公开 ABI、类型/环境表和平台/host 权限沿共享契约。原词法/包规则和其它 target 范围见上文，普通工程实测与来源见 [PLAN-1085](../../plans/archive/1085-av-parity-modules-and-global-state.md)。


## PLAN-1095 增量（普通工程组合收口）

普通 Auto 包/工程面（PLAN-1085 之上）新增：本地自由 fn 作值（工程绑定通道与
单源一致）；匿名 record 字面量/字段投影、try/finally、task 组合在同源共存；
CT 表达式与运行时列表/filter 同 session 组合。AGE node 声明在普通 Auto 面由
CST 投影为 `Item::Node`（名字+span，体不重投影），node view 文本经 979 producer
真实执行观察。工程恢复语义：坏编辑具名失败、恢复缓存命中且与冷编一致、双
session 不串 state/cache。共享语法/绑定/IR 改动仅按 AV 及共同正确性验证；非 AV
目标检查保 `#ignore` 与后续 owner。来源与逐 case 结果见
[PLAN-1095](../../plans/1095-av-parity-ordinary-project-composition.md)。

### 普通 Auto 包导入的类型边

普通 Auto 包前门（`auto-packages`）支持 `use mod: Type, item` 的成员清单、
`type Record = { field: T }` 的命名记录声明，以及返回位置的 `[]T` 列表拼写。
这些形状分别投影到已有的受检成员导入、记录和动态列表类型。解析后的类型专用
导入没有值初始化顺序边，仍须解析存在性、可见性和记录类型。模块、函数和常量
导入保留运行时模块图检查，全局值初始化依赖仍按实际读取和调用关系检查。
[PLAN-1111](../../plans/archive/1111-ase-local-todo-service.md) 用 013 后端覆盖
API → DB 的模块依赖和 DB → API 的类型依赖。普通 Auto 的命名记录构造将借用
文本复制进拥有文本的字段。AV 的 `with_forked_global_list` 允许独占宿主在
一个列表 cell 上隔离结构修改，失败时恢复旧缓冲和全局标量。记录和文本元素
保持只读共享。

## 层级模块身份、相对导入与反引号 FStr（PLAN-1188 P1–P3 完整沉淀）

> 来源：[PLAN-1188](../../plans/archive/1188-ace-a2r-coder-project-frontdoor.md)（P1+P2 于 2026-12-03 阶段合入，P3 于 2026-12-04 终审合入并归档；共覆盖 `auto-code-rs/auto` 17 模块与 `auto-coder/coder` 38 模块 + `pac.at` 的共用 ACE A2R 前门，两工程产品级业务验收继续归 [PLAN-984](../../plans/archive/984-ace-m2-os-apps.md)）。

- **点分层级模块 ID 与平铺兼容**：非 AGE 包面（`auto-packages` 等）接受由合法 ASCII 标识符段组成的点分模块 ID（`<dir>/<file>.at` → `<dir>.<file>`，`<dir>/mod.at` → `<dir>`；拒空段与 `..`）。平铺 ID 符号保持 `m{len}_{mod}` 逐字节不变；含 `.`/`-` 的模块 ID 走无冲突十六进制编码 `mh{len}_{hex}`。`input_hash` 与产物按规范排序模块 ID 计算，不随输入顺序或工程目录重定位漂移。
- **相对导入 `super` 与跨包/本包消歧**：`auto-packages` 裁剪支持 `use super.<path> [as alias]`、`use super.<path>: Item, …` 与 `pub use super.<path>`（其余冻结 profile 的 grammar ID 逐字节不变）。目录入口（无圆点 ID）的 `super.<x>` 指向同目录兄弟 `<dir>.<x>`，子模块（含圆点 ID）的 `super.<x>` 先上溯父目录再试同级兄弟；根模块无匹配 `super` 与 `super.super` 越层均具名拒 `source.module-path`。3 段及以上导入/限定访问中 `std.*` 保留给冻结标准库，其余同时命中跨包与本包层级模块（或同时命中本包模块与另一模块成员）时具名拒 `source.module-path-ambiguous`。
- **空/纯重导出 `mod.at` 与严格可见性**：包前门允许 0 词法叶空 `mod.at` 与仅含 `pub use` 的纯重导出 `mod.at`；跨模块限定访问重导出函数/常量（`mod.fn()` / `mod.CONST`）经绑定表解析。私有访问（`source.module-private`）、私有重导出（`source.module-reexport-private`）与模块环（`source.module-cycle`）保持严格拒绝，不因嵌套目录放宽可见性。
- **反引号 FStr 与普通包类型/语法投影（P2–P3）**：
  - `auto` 与 `auto-packages` 面统一脱糖反引号 FStr（`` `...` ``，支持未转义 `"`、`\n`、`\r`、`` \` ``、`\$`、`${expr}` 内嵌引号、`$ident.field` 点分路径与嵌套 FStr），与紧跟 `fn` 的运算符名 ``fn `+` `` 及字符字面量 `'`'` 零重叠；畸形/未闭合/空 `${}` 携精确原源码 span 报 `source.fstr-syntax`，并还原诊断与元数据 span 及原 `source_hash`；冻结 `packages-modules` 面保持 `source.lex` 拒绝。
  - 仅限 `auto` / `auto-packages`（通过独立 `auto-lambda-params` 等规则隔离，确保 `Closures` 等冻结面零额外漂移）：补齐 `qual-ty`（`mod.Type` / `[]mod.Type` / `?mod.Type` / `mod.Enum.Arm`）、`paren-generic-ty`、`auto-ternary-expr`、中缀 `x as T`、`var <name> <ty>` 未初始化声明（`Stmt::VarUninit`）、字符串字面量 `is` 模式、单行 `is` 臂字段/索引/复合赋值、`spawn` 作为 fn/方法名、参数/实参尾随逗号、无类型注解 lambda 参数及 `enum` `static fn`。
  - **包绑定与语义补齐**：存储位 `str` 归一化（tuple/`[]T`/命名与多载荷 `enum`/`!T`/局部与模块声明）；借用 `str` 与 `Option` 在构造器及跨模块传参的 owned 提升；`complete_auto_package`（`adapter.rs`）在普通 Auto 包模式对返回 `+` 拼接与 `Str` 局部变量的 `-> str` helper 做 owned `Str` 提升，同时保持 AGE 与单模块车道对 `-> str` 拼接的 `PLAN-116` 拒绝；`graft_package_stdlib_text` 自动链接隐式文本方法与双参 `find(sub, pos)`、`graft_package_integer_parse` 按需接枝 `.to_int()`、`to_string` 数值/文本接收者；空数组字面量 `[]` 按期望 `List<T>` 推导；`Map` 合成先于泛型模板实例化；单位变体比较/物化与 `.view` 借用 `str` 区分。
  - **A2R 运行时与所有权降低（`a2x-rust`）**：`coll.rs` 补 `a2x_str_display_bool` 与浮点 FStr 展示；`rt.rs` `getrandom_fill` 补 `#[link(name = "advapi32")]` 使独立 `rustc --edition 2021` 零额外 `-l` 参数即可链接通过；`print.rs` `clone_helper` 补 `Ty::Variant` 与 `Ty::List` 深拷贝；`lower_coll.rs` 修复 `u32` 列表索引窄化、借用记录参数/外部分支局部克隆与分支退出释放，同时保持 `ExprKind::Move` 对 `Ty::List` 的移动语义与 `mir.use-after-move` 拒绝。
- **永久验证入口**：`ace-core` 单测 `source::fstr::tests::plan1188_*`（2）、`source::packages::binding::tests::plan1188_*`（4）与 `plan116_helper_fn`（3）；`ace-a2x-worker` `lang_a2r_1115::v02_d_move_release_and_use_after_move_diag`；`auto-lang-ace-host` `p1188_nested_project_a2r`（日常 3 例 + `#[ignore]` `rustc` 冷构建 2 例）、`p1188_coder_frontdoor_gaps`（日常 14 例 + `#[ignore]` `rustc` 2 例）、`p1188_coders_frontdoor_gaps`（日常 11 例 + `#[ignore]` `rustc` 1 例）。
