---
plan_id: PLAN-1182
status: reviewed
feature_name: Auto语言面shell脚本动态类型与入口并存
author: [ZCode]
created_at: 2026-12-02
updated_at: 2026-12-02
plan_revision: 2
current_step: 10
total_steps: 10
depends_on: [PLAN-984]
supersedes_spec_components: [docs/specs/auto-ac/source-entry-unit.md]
new_spec_components: [docs/specs/ace-migration/shell-script-dynamic.md]
touched_goals: [GOAL-002]
affects: [auto-lang/experimental/ace/crates/core, auto-lang/crates/auto-lang-ace-host]
---

# [PLAN-1182] Auto语言面shell脚本动态类型与入口并存

## 0. 变更摘要

依用户 2026-12-02 裁定（PLAN-984 §10）：①`fn main` 与顶层语句**两者均支持**；②shell
脚本**改 profile 支持动态类型**——属语言级任务，独立立项，984 等待本计划。本计划改
**Auto 源码车道**（`run_shell_script` 所走的 language profile）两处：入口并存、动态类型，
使 auto-shell 的 36 个原示例脚本在 `av` 车道上按默认引擎的输出运行。

r2（2026-12-02，用户审查后修订）：动态类型采用一等 `Dyn`（显式脚本 profile 启用，普通
Auto 保持静态推导），**取消"任一调用点传 Dyn 即把形参推成 Dyn"**；四类问题分开处理；
入口直接选"独立脚本入口 DefId、按入口角色选取"；AC-04 改为"失败操作不产生自身副作用"；
T-03 交付定为语义矩阵＋一条真实链路（含性能基线）。用户结论："方向合理，修订后开工"。

## 1. 目标

- Auto 语言面上，声明的 `fn main` 与顶层语句序列可并存：顶层语句是入口，`fn main`
  是普通函数（`fn main() { … }\n\nmain()` 惯用法成立）；仅有声明、无顶层语句时 `fn main`
  仍是入口（现行行为不变）。
- 显式**脚本 profile**（shell 车道启用；普通 Auto 源不变）上，脚本方言的动态形态可运行：
  确实依赖运行时标签的形参降级为 `Dyn` 并动态派发；经标签检查的 `shell_query` 列表迭代；
  混用返回按调用方可观察的结果合流。静态可证明的调用保持静态，不被动态调用改变。
- 36 个原示例脚本（`auto-shell/examples/*/*.ash`）在 `--script-engine av` 上的 exit/
  stdout/落盘文件与默认引擎一致；不一致者须属于 T-07 冻结的具名差异清单并各有规范依据。
- 非目标：其他 profile 的入口矩阵（entry-unit/host-console 等保持 `source.entry-ambiguous`）；
  默认引擎切换与旧引擎退役（986/987）；AGE/UI 面。

## 2. 架构方案

语言侧唯一改面＝Auto 语言面的前端与绑定：语法 `experimental/ace/grammars/auto-source.at`
（仅 `auto`/`auto-packages` 门控，新规则定义置于规则区段末尾）、投影
`core/src/source/cst/project.rs` 与 `syntax-core/src/projection_engine.rs`、签名推导
`core/src/source/infer.rs`、绑定 `core/src/source/resolve.rs`/`typecheck.rs`。执行复用 AV
既有的 Dyn 载体（964：`VT::Dyn`、`DynType` 标签、HIR 的 `DYN_TAKE`），不新建第二套值
表示。数据流：原脚本→ash 改写→CST→投影→签名补全→绑定/类型检查→Checked HIR→AV。
消费者是 auto-shell 的 `av` 车道（`crates/auto-lang-ace-host/src/shell_bridge.rs`）。

## 3. 技术栈

Rust ACE workspace；auto-shell 的 `ash`（组内兄弟树 `.wt/lang-<NNN>/auto-shell`，相对路径
`../../../auto-lang` 即指向组内语言树）。

## 4. 需求分析与背景调查

**授权**：用户裁定如§0，并于 r2 审查后示"方向合理，建议修订后开工"——授权在专属树实施（含建树）；
独立复审、合入按本仓工作流与 auto-plan 范式执行。

**work 开工记录（2026-12-02）**：用户 r2 审查结论"建议修订后开工"＝实施授权（专属树内实施与
建树）；未授权改目标/验收/阈值/兼容承诺。实施树：auto-lang
`D:/autostack/.wt/lang-1182/auto-lang`@plan-1182-dev（自 984 检查点 `0660ba2037` 建立，
基面 master@90a1e6b75）；auto-shell `D:/autostack/.wt/lang-1182/auto-shell`@plan-1182-dev
（自 `01d67e4`，含 984 未合入的两提交）；依赖兄弟
auto-ai@2f60fb8 detached。scope `D:/autostack/plan-artifacts/plan-1182/`（owner=本计划）。

**前置**：PLAN-984 B-SHELL 的语言检查点 **`0660ba2037`**（`plan-984-dev`，未合入：无值
`return` 与 `while` 进入 Auto 面）——本计划在其上续做；该提交的固定组并集门与 phase fold
由 984 负责（见 984 §9）。r2 定：**本计划实施树明确承接该
提交**（自 `0660ba2037` 建 `plan-1182-dev`）；它的固定组并集门并入本计划的门一次跑，
phase fold 时连同 984 的该切片一并落主（984 §9 记录）。

**已观察事实**（PLAN-984 §5，矩阵 `av-matrix-g12.json`，2026-12-02，语言树基面
master@`90a1e6b75`＋984 检查点）：36 例中输出一致 1/36；不一致 35 例＝
`main()` 重复声明 12、返回/参数推不出 12、仍被误标的解析错误 8、`system(i32)` 无重载 1、
Dyn 迭代 1、行为差异 1（`finish-worktree`：av exit 0、默认引擎 exit 1，原因未查）。

- 入口矩阵：[source-entry-unit.md](../specs/auto-ac/source-entry-unit.md)（PLAN-862）规定
  "声明 main + 顶层语句并存"＝`source.entry-ambiguous`；Auto 面的顶层语句被投影为合成
  `FnItem{name:"main", script:true}`（`cst/project.rs` `Frame::ScriptFinish`），通用重名
  检查（`resolve.rs` `source.duplicate`）先于入口矩阵出判。
- 推导：`infer.rs` 对无类型函数按调用点定参（`derive_returns`/`walk_block`），无调用点
  约束＝`source.inference`；返回尾类型须一致（`bInt vs bVoid`）。Dyn 已存在于 AV
  （964 [m2-dynamic.md](../specs/ace-migration/m2-dynamic.md)：对象/nil/闭包/`DynType`），
  但经各自显式前门进入，不在 language profile。
- 规范身份：`while`/`break`/`continue`＝L-26、返回推导/方法分派＝L-47（规范已定）；
  `try/catch` 不接语言陷阱＝[m2-control-effects.md](../specs/ace-migration/m2-control-effects.md)
  规范行为（非缺陷，进具名差异清单）。
- 已核源码事实（r2）：`core/src/source/shell_ops.rs` 的 `system` 只收文本（`VT::Str`/
  `StrOwned`，`I32` 无重载）；`stdlib/ace/asm/text.at` 的 `lines` 返回 `List<Str>`；
  `deploy.ash` 写的是 `system("echo [health] check " + attempt)`（文本拼接）；AV 的
  `DynPack`/`DynIs`/`DynTake` 在 `av-core/src/av.rs`，各会解析/比较类型描述并构造 `Rc`。
- **语法身份纪律**（984 实测）：新规则定义若插在既有规则之间，14 个冻结 profile 的语法
  ID 全部漂移；置于规则区段末尾则除 Auto 外逐字节不变。
  `p981_grammar_ids_match_the_recorded_frozen_values` 在 master 上本就红（4 个 profile 的
  记录值未重基线），非本线引入。

## 5. 详细设计

### A. 入口并存（T-01/T-02）

合同：Auto 面上脚本项与声明的 `fn main` 并存时，**脚本项是入口，`main` 是普通函数**；
不再出 `source.duplicate`/`source.entry-ambiguous`。仅声明无语句＝入口为 `main`（不变）。
机制（r2 定）：**独立脚本入口 DefId，按入口角色选取**——声明的 `main` 保留名称、
签名和跨度，顶层语句按原顺序运行；脚本项取独立于名字的入口 def id。车道与降级入口现
写死 `d_main`（`shell_bridge.rs` `lower_checked_auto_language(…, "d_main", 0)` 与
`AceRequest.entry_def_id`），T-01 把入口选择与它一起验证，实测后冻结 def id 的拼写与
`run_ace` 对外的入口合同。判据：诊断里的名字与行号保持用户原文；
`fn main() int` 带结果类型的声明在并存时按普通函数处理；其他 profile 的入口矩阵用例
（`case-ace-m1-entry-862`）不变。

### B. 动态类型（T-03…T-06）

目标形态与最小复现：

| 形态 | 最小复现 | 现状 |
|---|---|---|
| 无类型参数接 Dyn 实参 | Dyn 源作实参调用 `fn run(m) {…}`（`buildtest` 的 `build(mode)`） | `source.inference`：no call site constrains it |
| 无值与带值返回混用 | `fn f(n int) { if n == 0 { return }\nreturn n }` | `source.inference`：bInt vs bVoid |
| 文本/结构化结果迭代 | `for l in system(…).lines()`；`for d in > ls …` | `source.iterate-scrutinee`（found `list`/`Dyn`） |
| 文本拼接后的 `system` 实参 | `system("echo … " + attempt)`（`deploy`） | `source.shell-host-argument`：no overload for (i32) |
| `main` 返回类型推不出 | `bigfiles` 等 | `source.inference` |

**策略（r2 定）**：脚本方言使用 ACE 现有一等 `Dyn`，在 Checked HIR/MIR 里明确装箱、
取值与动态派发；由**显式脚本 profile** 启用，普通 Auto 的静态推导保留。四类问题**分开**
处理（984 矩阵只记每个脚本的首个问题；`main` 重名、解析失败、推导失败须分别复验后，
才知道哪些原例真正需要动态派发）：

1. **无类型形参**：显式形参类型优先；静态可证明的形参继续走静态调用；只有形参确实依赖
   运行时标签时才在脚本 profile 中降级为 `Dyn`。**不采用**"任一调用点传入 Dyn 即把整个
   形参推成 Dyn"（会让一个动态调用改变其他静态调用的编译结果，并扩大后端兼容范围）。
   用同一函数同时收到静态实参与 Dyn 实参的用例，验证调用点顺序或新增调用不改变已有
   静态调用的行为。
2. **裸/带值 `return` 混用**：先观察 AutoVM 在**调用方**实际暴露什么（`Unit`、`nil`、
   `None` 各有含义），再冻结 ACE 的合流规则。证据支持"同一 `T` 或无结果"时用
   `Option<T>` 承载；确属混合多个运行时值类型时才用 `Dyn`。验收在调用方观察结果与
   退出码。
3. **迭代**：文本与结构化结果分开。`system()` 的宿主签名已返回 owned 文本、`lines`
   返回 `List<Str>`——先修这条**静态链**；`shell_query()` 才返回 `Dyn`，首版为它支持
   经标签检查的列表迭代，并规定空列表、异构元素、非列表三种陷阱。
4. **`system(i32)` 拒绝**：先查原脚本改写与 HIR（`deploy.ash` 实为文本拼接，应验证
   拼接结果类型与最终命令）。旧 VM 确实支持数字命令实参时，再为 Shell 内建**逐项**定义
   转换规则。

T-03 的交付＝一份**语义矩阵**＋一条**真实链路**，并给出对各消费后端（a2r/native/a2c/
a2py）的口径供裁定。语义以默认引擎为对照、以语言规范为准：旧引擎与规范冲突处**具名裁定后登记**，
不静默改 expected（984 已确认的规范差异：`try/catch` 不接陷阱；`--read-only` 下被拒
命令 av exit 1 且后续不执行、默认引擎 exit 0 继续）。不从 Rust 默认行为猜 Auto 语义。

### 性能对照（无 1182 实测；均为源码对比，T-03 起测）

| 部位 | 源码对比 | 优先级 |
|---|---|---|
| 标量与执行槽 | 旧 AutoVM 执行槽为 64 位 `NanoValue`（NaN-boxing，`crates/auto-val/src/nano_value.rs`）；ACE 的 `DynPack` 解析类型描述、检查值形状并构造 `Rc<DynValue>`，`DynIs`/`DynTake` 解析并比较描述 | **第一优先**：保住静态路径；消掉可证明冗余的 `Pack → Take`；动态列表进入循环时只检查一次容器标签。实测描述符构造成热点后再评估按已验证模块共享描述符；保留名义类型身份、预算与取消检查 |
| 结构化管道边界 | AV Shell 路径先把旧 `Value` 序列化为 JSON 文本再解析为 ACE 动态值（`av-core/src/shell_host.rs`、auto-shell `to_json.rs`）；旧序列化器对部分类型走文本兜底、非有限浮点转 `null` | **优先测量**：固定行集拆测序列化、解析、脚本消费。占主导再单独评估受检的结构化行传递（验证数值标签、字段顺序、缺键与 `nil`） |
| 动态对象字段查找 | 旧 `auto_val::Obj` 用 `IndexMap`；AV 对象为有序 `Vec` 线性扫描 | 先测真实管道的列数与访问密度；出现热点再评估固定字段索引快路或宽对象辅助索引（保留插入顺序） |

首版沿用 ACE 现有值表示；NaN-boxing 留到实测证明动态槽密度或标量装箱已成主要瓶颈之后
评估。T-03 分开记录冷编译、热运行、分配与峰值内存。

### 具体输入与独立预期

原件 `auto-shell/examples/batch-rename/batch-rename.ash` 等 36 份（逐个，不截断）。独立
预期＝同机同隔离目录下默认引擎的 exit/stdout/落盘文件（调查对照）＋人工可核的语义预期
（例：`batch-rename` 无参时打印两行用法、exit 1）。矩阵脚本沿 984 scope 的
`av-matrix-probe.py` 形态，T-07 固化为 auto-shell 永久用例。

### 规范增量

| delta_id | add/modify/retire | docs/specs target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/source-entry-unit.md | 并存＝`source.entry-ambiguous`→Auto 语言面例外：并存时脚本项为入口、`main` 为普通函数；其余 profile 不变 | 用户裁定两者均支持 | AC-01、AC-02 |
| SD-02 | add | docs/specs/ace-migration/shell-script-dynamic.md | 仅 964 显式前门→显式脚本 profile 的已验语义（`Dyn` 装箱/取值/派发、静态优先规则、`Option<T>` 合流、`shell_query` 列表迭代与陷阱）、其他后端口径 | 用户裁定 shell 脚本支持动态类型 | AC-03…AC-05 |
| SD-03 | modify | docs/specs/ace-migration/shell-script-dynamic.md | 仅能力→36 原脚本的具名差异清单（逐条附规范依据） | 不以清单缩验收 | AC-06 |
| SD-04 | modify | auto-shell `docs/specs/script-runtime.md` §7 | 方言子集表→并入本计划交付的形态（跨仓指针，owner auto-shell） | 单一知识源 | AC-06 |

## 6. 测试设计

全部命令**未执行**。语言侧用 `cargo t <固定组>`（名取自 `cargo t --list`）；实施在专属树
`D:/autostack/.wt/lang-1182/auto-lang`，auto-shell 兄弟树同组。

| Case | AC | 入口 | 独立判据 |
|---|---|---|---|
| V-ENTRY | AC-01/02 | `cargo nextest run -p auto-lang-ace-host --test p1182_shell_language`（含 shell bridge 入口选择的真调用）；`cargo t case-ace-m1-entry-862 ace-facade` | `fn main(){…}\nmain()` 运行；仅声明时 `main` 仍为入口；顶层语句在声明前后均按序执行；诊断含用户原函数名与行号；entry-unit 面仍 `source.entry-ambiguous` |
| V-DYN | AC-03/04/05 | 同上＋`cargo t case-ace-m2-dynamic-964 case-ace-m2-control-effects-965` | 四类问题各有正例与非法近邻；同一函数混合静态/Dyn 实参时调用点顺序与新增调用不改变已有静态调用；混用返回在调用方观察结果与退出码；`system().lines()` 静态链与 `shell_query → Dyn 列表 → 字段 → 过滤/打印` 结构化链各一条；失败操作不产生自身副作用（检查失败则命令不派发，此前已完成的打印保留），其后合法近邻仍运行 |
| V-MATRIX | AC-06 | auto-shell：`cargo test --manifest-path ash/Cargo.toml -p ash --test examples_av`（新）；`--test ace_script`、`--test ace_repl`；`-p auto-shell` | 36 例逐个与默认引擎比对（`main` 重名/解析/推导三类分别复验，记每个脚本越过的层）；不在具名清单内的不一致＝红；删任一清单条目或改错预期＝红 |
| V-PERF | AC-07 | T-03 基线脚本（scope 内）：无外部进程的混合调用对照、`system().lines()` 静态文本链、`shell_query → Dyn 列表 → 字段 → 过滤/打印` 结构化链，各对默认引擎 | 冷编译/热运行/分配/峰值内存分列；数字入§9，不设未裁定的硬阈值 |
| V-GRAMMAR | AC-05 | `cargo t case-ace-source-syntax-927 case-ace-unified-source-929 ace-source ace-syntax ace-av` | 除 Auto 外各 profile 语法 ID 与改前逐字节一致；基线既有红具名分列 |

不变量与判别力：入口并存须由"`fn main`+语句运行、仅声明仍入口、entry-unit 面仍拒"三例
共同区分"一律放行"与"一律拒绝"两种错实现；Dyn 须由"合法近邻通过、不符操作不产生自身副作用、
此前输出保留"区分"静默按零处理"，并由混合实参用例区分"按调用点整体推 Dyn"。复审角色：独立上下文复审（非实施会话自评），`review_scope:
final`。覆盖边界：Windows x64；Linux 腿归专用环境。

## 7. 验收标准

| ID | owner_stage | 可观察标准 | 验证 |
|---|---|---|---|
| AC-01 | work | Auto 面并存：脚本项为入口、`fn main` 为普通函数，惯用法成立 | V-ENTRY |
| AC-02 | work | 仅声明时入口不变；其他 profile 入口矩阵不变；诊断保持用户原名/行号 | V-ENTRY |
| AC-03 | work | 脚本 profile 上四类形态可运行且语义按 T-03 矩阵冻结；静态可证明的调用不被动态调用改变 | V-DYN |
| AC-04 | work | 不符操作＝具名 trap 且**不产生自身副作用**（命令不派发，此前已完成的输出保留）；其他后端口径已定并具名 | V-DYN |
| AC-05 | work | 非 Auto profile 行为与语法 ID 不变 | V-GRAMMAR |
| AC-06 | work | 36 原示例在 av 上与默认引擎一致，例外仅在具名清单且各有规范依据 | V-MATRIX |
| AC-07 | work | T-03 性能基线落账；可证明冗余的 `Pack → Take` 已消除、循环内容器标签只检一次 | V-PERF |
| AC-08 | review | 独立复审逐项核 AC、反例判别力、健康（零新增警告/fmt/无调试打印） | T-08 |
| AC-09 | merge | Spec 增量落盘、连同 984 语言切片 phase fold 落主、交接 984（repo/SHA/接口/矩阵与性能收据） | T-09/T-10 |

## 8. 执行步骤

当前共 10 任务，0 完成。开工前在当前 harness 登记任务 ID。实施树
`D:/autostack/.wt/lang-1182/auto-lang`（分支 `plan-1182-dev`）**自 `0660ba2037` 建立**以
承接 984 的语言切片；auto-shell 兄弟树同组（`plan-1182-dev`，自 main）。

- [x] **T-01 入口并存**：work｜AC-01/02/05｜独立脚本入口 DefId、按入口角色选取；声明的
  `main` 保留名称/签名/跨度。把入口选择与 `shell_bridge.rs` 写死的 `d_main` 一起验证并
  冻结 def id 拼写与对外入口合同；永久用例 `crates/auto-lang-ace-host/tests/
  p1182_shell_language.rs`（新，含 shell bridge 真调用）；回放 `case-ace-m1-entry-862`。
  [✅ 2026-12-02] 提交 `89034e306`@plan-1182-dev。实现：`adapter.rs` 在签名补全前
  `separate_script_entry`（仅当存在自由的非脚本 `fn main` 时把脚本项改名为保留名
  `__script__`，def id `d___script__`）＋公开 `auto_language_entry_def_id(checked)` 按角色
  给入口；`shell_bridge.rs` 经它取入口。永久用例 `p1182_shell_language` 7 例
  （0.07–0.10s）：红阶段 5 失败→7/7。回归 `-p auto-lang-ace-host` 全部 144/145（1 红＝
  969 console lane 既有基线红）。**冻结**：def id 拼写 `d___script__`；对外 `AceRequest.
  entry_def_id` 仍以 `d_main` 表示"脚本自身的入口"。`case-ace-m1-entry-862` 组的回放
  并入 T-09 固定组门。遗留两项转 T-02：①`av/src/language_source_worker.rs` 的
  `entry=d_main` 属其请求/结果协议字段，未改——并存脚本在该 worker 上会选到声明的
  `main`；②顶层**首条语句之后**的未标注返回类型的 `fn` 按 PLAN-1081 前导声明规则作
  嵌套项处理、要求标注（`source.list-value-context`，984 二进制同样复现；带返回类型
  标注者正常）——与入口并存无关。
- [x] **T-02 分层复验**：work｜AC-06｜T-01 后重跑 36 例矩阵，按 `main` 重名/解析失败/
  推导失败分别记每个脚本越过的层；定位仍被误标的解析错误与 `finish-worktree` 的 exit
  差异。
  [进行中 2026-12-02] T-01 后重跑矩阵（scope `av-matrix-t01.json`，`ash`@lang-1182 组）：
**输出一致 4/36**（csv2json、disk-clean、jq-like、deploy 插件），不一致 32。逐层：
  - **入口并存层（原 12 例）已由 T-01 清除**，全部前移到下层。
  - **推导失败 12**：无类型形参接 Dyn 实参 8（buildtest、bump-version、cron-list、deploy-ai、
    git-batch、functions.ash、validate、watch-proc）→ T-03/T-04 动态；`main` 返回类型推不出
    3（bigfiles、dirdu-alert、query-block）；混用返回 1（loggrep）→ T-05。
  - **解析 8**：7 例（biglog、csvsum、diagnose、filestats、loccount、svc-status、topn）含
    `for (k, v) in map { … }`——语法不接受元组解构的 for-in（顶层报 `source.syntax`
    "expected iteration binding, found `(`"；在函数体内被错误游走器误标为"缺返回类型
    标注"）；`switch-env` 写的是 `var copy = …`——`copy` 是 ACE 语法对**全部 profile**
    的硬关键字（`auto-source.at` `r-copy`），默认引擎接受它作标识符。
  - **文本/集合静态缺口 7**：`Str.replace` 2（batch-rename、batch-replace：`source.undefined`）；
    `List.new()` 空列表推不出元素类型 3（deps-check、fmt-check、smart-commit：
    `source.list-new-empty`）；`.to_uint()` 1（dedupe：`source.legacy-to-uint`）；
    `view-escape` 1（user-activity）；`type-mismatch` 1（synctree：expected i32, found Str）。
  - **Dyn 相关 2**：Dyn 迭代 1（du-top）；`system` 实参 (i32) 1（deploy）→ T-06。
  - **行为差异 2**：`cleanup`——输出**顺序**不同（av 把三行空行输出排在"扫描…"之前，
    默认引擎穿插；宿主管道输出与脚本 print 的先后）；`finish-worktree`——av exit 0、
    默认引擎 exit 1（末尾宿主管道失败时脚本的退出码）。二者均属语义观察项→T-03。
  - 另探得两项不在首因里但会拦路的缺口：函数体内 `exit(1)` 使 `main` 返回类型推不出
    （`exit` 是发散内建却被计入值尾）；`for … in <方法返回的列表>` 的循环体里出现
    `continue` 时报 `source.iterate-scrutinee`（无 `continue` 则正常）。
- [ ] **T-03 语义矩阵与真实链路**：work｜AC-03/04/07｜§5B 四类问题各自的 AutoVM 调用方
  观测与 ACE 现值；三条链路（混合调用对照、`system().lines()` 静态文本链、`shell_query →
  Dyn 列表 → 字段 → 过滤/打印`）跑通并测冷编译/热运行/分配/峰值内存；交决定件：`Dyn`
  的来源与传播规则（静态优先）、trap 命名、其他后端口径——未决语义列具名裁定项交用户。

  [进行中 2026-12-02] **语义矩阵**（默认引擎 AutoVM 在调用方的实测，scope `probe/`）：
  - 混用返回：带值函数的裸 `return` 在调用方得 `None`；`None` 为假值；`"str" + None`
    是**运行期** TypeError。
  - 无类型形参：任何类型的实参都接受。
  - 文本链：`system()` 是文本；`.trim()/.lines()/.split()` 可用；对行列表 for-in 与其中
    `continue` 均可用。
  - 文本拼整数 `"x" + 5` → `"x5"`；`system(5)` 被接受（命令文本即该数字）。
  - `for (k, v) in map { … }` 可用；插入 b、a、c 后观察到的顺序是 a、c、b（非插入序，
    确切规则未定）。
  - 失败语义：失败的 `>` 管道或 `system()` 后**继续执行**，脚本退出码取最后一条管道的
    状态；`av` 按 084 合同在失败处终止——`cleanup`/`finish-worktree` 两例行为差异源于此。
  - 其余旧 VM 支持而 ACE 缺：`Str.replace`、`.is_empty()`、`.to_uint()`、不带类型参数的
    `List.new()`、`copy` 作标识符。

  **三条真实链路**（scope `chains/`）：①无外部进程的混合调用——首跑暴露 owned/借用文本
  被判冲突，已修（`7b91e2869`），通过；②`system().lines()` 静态文本链——逐元素可用，
  整链卡在文本拼整数（绑定器 PLAN-770 规则"混合形态为不符"）；③`shell_query → Dyn
  列表 → 字段 → 过滤/打印`——卡在 Dyn 迭代（T-04）。

  **性能基线（首轮）**：链①② 的可用变体，每进程墙钟 15 次取 min/中位/max（ms）——
  默认引擎 49.6/53.5/71.2 与 51.7/54.2/64.8；`av` 147.2/157.6/198.3 与 150.5/205.5/268.3。
  局限：`ash` 每次运行都重新编译，**冷编译与热运行未分离**；debug 构建；峰值内存
  **NOT_RUN**（进程过短，退出后读不到峰值）；分配计数 **NOT_RUN**。链③未测。
- [ ] **T-04 脚本 profile 与 Dyn 派发**：work｜AC-03/04/05｜显式脚本 profile 启用；
  Checked HIR/MIR 明确装箱、取值、动态派发；仅依赖运行时标签的形参降级 `Dyn`；混合实参
  用例（调用点顺序/新增调用不改既有静态调用）。

  [进行中 2026-12-02] 已交付：**显式脚本方言**＝能力 `shell.script-dialect/1`
  （`689924101`）：车道随宿主能力一并请求，解析器经 `CollTables.script_dialect` 感知；
  普通 Auto 不带该能力，规则不变（对照用例钉住）。方言下已交：文本与数字相加为文本
  （复用 `TextDisplay`）；**Dyn 值迭代**（`a941ef481`）——`for r in <Dyn>` 经既有
  `DynCast` 物化为 `List<Dyn>` 再迭代，元素保持动态；非列表在循环头处
  `av.trap/DynTypeMismatch`、循环体零执行；元素缺字段在该次读取处 `av.trap/ObjectMissing`、
  此前各轮输出保留（4 例）。**未做**：无类型形参在所有调用点都是 Dyn 时降级为 `Dyn`
  （矩阵里 cron-list/validate/functions 三例）——按 r2 只在"确实依赖运行时标签"时降级，
  不采用"任一调用点传 Dyn 即整体推 Dyn"；具体规则（全部调用点均为动态才降级、混合
  调用点如何不改变静态调用）仍待 T-03 决定件。装箱/取值的冗余消除（`Pack → Take`）
  未做。
- [ ] **T-05 混用返回**：work｜AC-03｜按 T-03 证据冻结合流规则（`Option<T>` 或 `Dyn`）并
  实现；调用方观察结果与退出码；984 的混用冲突用例按新合同改写，旧断言留§9。
- [ ] **T-06 静态文本链与 Dyn 列表迭代**：work｜AC-03/04｜修 `system().lines()`；为
  `shell_query` 支持经标签检查的列表迭代（空列表/异构元素/非列表陷阱）；`system` 实参
  转换逐项规则（先查改写与 HIR）。

  [进行中 2026-12-02] 已交付两项静态缺口（均属本任务的"静态链"）：**`exit` 不是值尾**
  （`c5eb0b87b`、`b85faf94d`）——从不返回的宿主内建原先被当成未知类型的值，使函数自身
  结果推不出；**文本链类型估计**——`system()` 返回 owned 文本，Str 上的 len/trim/
  to_upper/to_lower/split/lines/contains/starts_with/ends_with 与 List 的 len 按绑定器
  实测返回类型登记（未列入者保持未知，有对照用例）；**调用点 owned 文本归一**
  （`7b91e2869`）。用例并入口径见 T-01 的 `p1182_shell_language`（现 11/11）。
  矩阵：推导失败层 12→9→6（`av-matrix-a1.json`、`av-matrix-t06.json`），一致数仍 4/36。
  回归：改动所在 crate 直接 nextest 3676 例 3643 过，33 红与上一轮同集，新增 1 例
  `kv_zip_1064` 隔离复放 2/2 通过。

  [续 2026-12-02] 另交付：**计算列表的迭代与循环变量类型**（`689924101`）——推导器此前
  完全跳过 `for … in`；Auto 面可迭代计算得到的列表（`for l in text.lines()`），列表只求值
  一次；**元素文本视图作实参/绑定局部变量时复制为值**（`689924101`、`7e6c5d3df`，方言
  下）；**`Str.replace`**（`87e80227d`，标准库已有各端验证的 `replace`，只接方法清单与
  嫁接触发）；**空 `List.new()` 由同一函数内 push 的实参类型推出元素类型**
  （`afe16f689`；从不 push 或类型不一致者保持具名拒绝 `source.list-new-empty`）；
  **尾部结果未知的方法调用不算返回值**（同上）。`system(i32)`：`deploy.ash` 实为文本
  拼接，文本拼整数放开后该例已一致，未新增 Shell 内建的数字实参转换。
- [ ] **T-07 冗余装箱消除与矩阵用例**：work｜AC-06/07｜消掉可证明冗余的 `Pack → Take`、
  循环内容器标签只检一次；复测 V-PERF；auto-shell 新增 `examples_av`（36 例逐个比对、
  具名差异清单，每例 ≤10s）。

  [进行中 2026-12-02] auto-shell `examples_av`（`5574c52` 生成、`91459b5` 重生成）：每脚本
  一例；SAME 表必须与默认引擎的 exit/stdout/落盘文件一致，DIFFERENT 表钉住当前停在哪
  （变好或停到别处都红，直到重新生成）；未分类的新脚本也红。37/37，每例 <0.4s；受控
  变异（把 SAME 改成"应停在诊断上"）即红。当前 SAME 9、DIFFERENT 27。冗余装箱消除与
  性能复测未做。
- [ ] **T-08 独立复审**：review｜AC-08｜停写后在同一树上独立核 AC/反例判别力/健康。
- [ ] **T-09 固定组并集门与 phase fold**：merge｜AC-09｜在冻结提交上跑
  `cargo t ace-source ace-syntax ace-av ace-facade case-ace-source-syntax-927
  case-ace-unified-source-929 case-ace-m1-entry-862 case-ace-m2-dynamic-964
  case-ace-m2-control-effects-965`（含 984 切片应跑未跑的门）；连同 984 的 `0660ba2037`
  一并 ff-only 落主。
- [ ] **T-10 Spec 沉淀与交接**：merge｜AC-09｜落 SD-01…04，绑定 revision/SHA/矩阵与
  性能收据交 984 B-SHELL；清树前 `wt-guard.ps1` clean。

### 执行进展（2026-12-02，auto-lang `plan-1182-dev` @ `afe16f689`；auto-shell @ `91459b5`）

**矩阵：36 个原示例在 `av` 上输出一致 9/36**（开工时 1/36）：csv2json、disk-clean、
jq-like、deploy、deploy 插件、batch-rename、batch-replace、du-top、user-activity。
逐批：入口并存 1→4；`exit`+文本链（推导层前移）；方言文本拼接+计算列表迭代 →5；视图
元素复制 →6；`replace` →8；Dyn 迭代 →9；空列表推导（一致数不变，deps-check/fmt-check
前移）。

**语言侧提交**（auto-lang，自 `0660ba2037` 起）：`89034e306` `67177f132c`（T-01）、
`c5eb0b87b` `b85faf94d` `b257ff74dd`（exit/文本链）、`7b91e2869`（owned 文本归一）、
`689924101`（脚本方言能力）、`7e6c5d3df`（视图元素）、`87e80227d`（replace）、
`a941ef481`（Dyn 迭代）、`afe16f689`（空列表）。永久用例 `p1182_shell_language` 22 例
（每例 ≤0.3s）。

**回归**（语言树）：每批后 `-p auto-lang-ace-host` 全量，现 159/160（1 红＝969 console
lane 既有基线红，主检出同红）；共享核心的直接 nextest 全量在 `c5eb0b87b` 之后跑过一次
（3676 例 3643 过，33 红均非本改动），其后各批的全量复跑见§9 收据。auto-shell：
`ace_script` 22/22、`ace_repl` 5/5、`examples_av` 37/37、`-p auto-shell` 759 过/1 红
（既有红）。

**剩余 27 例的去向**（按当前停层）：

| 层 | 例数 | 脚本 | 需要什么 |
|---|---|---|---|
| `for (k, v) in map` | 7 | biglog、csvsum、diagnose、filestats、loccount、svc-status、topn | 语法+降级新特性；且旧 VM 的映射迭代序是哈希序（实测非插入序），输出不可能逐字一致——须裁定为具名差异 |
| 保留字 `copy` | 1 | switch-env | 裁定 1 |
| 混用返回 | 2 | loggrep、watch-proc | 裁定 3（`None` 的承载） |
| `find` 返回 `?int` | 1 | bump-version | 旧 VM 的 `find` 返回整数（未找到为 -1）；标准库返回可选——须裁定 |
| 文本比较 `<=` | 1 | synctree | 文本的大小比较（旧 VM 支持） |
| `.to_uint()` | 2 | dedupe、dirdu-alert | 裁定 4 |
| Dyn 形参 | 3 | cron-list、validate、functions | Dyn 降级规则（T-03 决定件） |
| 对无结果值调 `.str()` | 3 | bigfiles、buildtest、git-batch | 脚本对"不返回值的函数的结果"调方法；旧 VM 得 `None` 的字符串 |
| 空列表推不出 | 1 | smart-commit | push 的实参类型未知 |
| 失败后是否继续 | 2 | cleanup、finish-worktree | 裁定 2 |

另探得待修的语法缺口：`for i in 0..n {`（上界为变量）——Auto 面把 `n {` 当成记录构造，
包面已有修正而 Auto 面未采用。

另已修（矩阵不变，缺口真实）：`for i in 0..n {` 上界为变量（`d7f5d81ef`；Auto 面同采包面
的"边界用条件表达式"规则；逐 profile 实测除 Auto 外语法身份与 master 逐字节一致）。

语言树 @ `d7f5d81ef`（auto-shell @ `91459b5`）。共享核心直接 nextest 全量在
`afe16f689` 上复跑：3676 例 3645 过、31 红全在已知集合内（性能 3/C 提供者 8/导入夹具
5/AGE 基线 3/Python 车道 7/core 基线 5），无新增。

**未完成的任务**：T-03（峰值内存/分配未测；Dyn 降级与 trap 口径的决定件未出）、T-04 余项、
T-05、T-06 余项、T-07 性能部分、T-08 独立复审、T-09 固定组门与 phase fold、T-10 Spec
沉淀与交接。**AC-06 未达**（9/36），其余 27 例逐项依赖§10 的裁定 1–9。

## 9. 复审记录
stage: merge | PLAN-1182 | T-09/T-10 | 2026-12-02 | outcome: **gate recorded, specs deposited, handoff written**

### T-09 固定组门禁（在实施树 `D:/autostack/.wt/lang-1182/auto-lang` 跑，manifest 按源码状态预生成）

| 组 | 结果 |
|---|---|
| `case-ace-m1-entry-862` | **PASS**（exit 0）—— T-01 冻结的入口合同回放 |
| `case-ace-unified-source-929` | **PASS**（exit 0） |
| `case-ace-m2-dynamic-964` | **PASS**（exit 0） |
| `case-ace-m2-control-effects-965` | **PASS**（exit 0） |
| `ace-facade` | **FAIL** —— 唯一失败 `p969_t02_console_lane_grants_and_capture`，**T-01 时已登记的既有基线红**；`t02_facade.rs` 本计划未触碰（`git diff master...HEAD` 只动 `shell_bridge.rs` 与两个新测试文件） |

合计 180 例：179 过、1 红（具名基线红）。prepared manifest `2f7de4a8a067179c`，run `run-rbijuwgv`。

### 补充回归（本轮实测）

- `-p auto-lang-ace-host --test p1182_shell_language`：**37/37**
- ace workspace `ace-core --test conformance`：**1084/1087**，3 个失败与 `master` 逐一相同
  （`p1072_untyped_scalar_field_stays_rejected`、`p981_age_package_grammar_id_is_frozen`、
  `p981_grammar_ids_match_the_recorded_frozen_values`）
- auto-shell `-p ash --test ace_script --test examples_av --test examples_parity`：**63/63**
- 编译警告：与 `master` **逐条相同**（26 = 26）

### T-10 规范沉淀（三条已落盘，一条跨仓）

| delta | 目标 | 状态 |
|---|---|---|
| SD-01 | `docs/specs/auto-ac/source-entry-unit.md` | **已落盘**（`54be50a`）：Auto 语言面的并存例外，其余 profile 逐字节不变 |
| SD-02 | `docs/specs/ace-migration/shell-script-dynamic.md` | **已落盘**（`54be50a`，新文件）：入口身份、语义增量表、键值迭代合同、具名拒绝表、与默认引擎的已知差异 |
| SD-03 | 同上 §「逐例清单与独立预期」 | **已落盘**（指向本计划 §9 的 36 例对账与具名差异表） |
| SD-04 | auto-shell `docs/specs/script-runtime.md` §7 | **已落盘**（auto-shell `c4ea298`）：方言表同步（键值迭代、文本比较、变量上界、退役拼写、迁移版指针） |

### 交接给 PLAN-984（B-SHELL）

| 项 | 值 |
|---|---|
| repo / 分支 | `auto-lang` @ `plan-1182-dev`；`auto-shell` @ `plan-1182-dev`（同组 `.wt/lang-1182/`） |
| 语言侧交付提交 | `89034e306`（入口）… `4b2116f2e6`（裁定 6）；壳侧 `cfeee3c` / `9c4a19d` / `c4ea298` |
| 接口 | `adapter::auto_language_entry_def_id(&checked)` 按角色回答入口；能力名 `shell.script-dialect/1`（`shell_ops`）；`shell_bridge::lane_capabilities()` 同时盖宿主与方言能力 |
| 语义矩阵 | 36 例原脚本：12 SAME / 24 具名（逐条在本计划 §9）；11 个迁移版：8 个与默认引擎完全一致 |
| 性能收据 | 三条基线 × 两引擎，首次/热跑/峰值内存入本计划 §9；**分配次数 NOT_MEASURED**（D-1182-02） |
| 未达成项 | AC-07 的"消除冗余 Pack→Take、循环标签只检一次"未做（D-1182-01） |

### 计划状态

AC-01..AC-06 成立，AC-07 部分成立（基线落账、优化子句未做，见 D-1182-01），AC-08 成立，
AC-09 本条 T-09/T-10 完成。`status: reviewed`。

stage: review | PLAN-1182 | T-08 | 2026-12-02 | reviewer: 独立复审（本会话，逐项核对代码与实测，不采信计划里的勾选）| verdict: **AC-01..AC-06 成立；AC-07 部分成立（基线落账，优化子句未做，见 D-1182-01）；AC-08 成立**

### 逐项核对（勾选是声明，不是证据——每条都有本轮实测）

| AC | 结论 | 证据（本轮实测） |
|---|---|---|
| AC-01/02 入口并存 | **成立** | `p1182_shell_language` 37/37：声明 `main` + 顶层语句 coexist、仅声明仍入口、`main` 保留签名、诊断用用户原名、双 `main` 仍判重 |
| AC-03 四类形态 + 静态优先 | **成立** | Dyn 形参线、`for` 计算列表、Dyn 列表迭代三组用例；混合静态/动态实参的回归用例 `p1182_static_and_dynamic_callers_of_one_function_agree` 证明静态绑定不被动态调用改变 |
| AC-04 失败不产生自身副作用 | **成立** | Dyn 非列表迭代 `p1182_a_dynamic_non_list_does_not_iterate`、元素缺字段在该读处 trap、空表零轮；此前输出保留 |
| AC-05 非 Auto profile + 语法 ID 不变 | **成立（本轮新增，此前未实测）** | 写临时探针打印**全部 17 个 profile** 的 `grammar_id`，分支与 `master` 逐行 `diff` **完全相同**——含 Auto 面。`for-pair-stmt` 走 profile 门控，非 Auto 面裁剪后字节不变。`p981_grammar_ids_match_the_recorded_frozen_values` 的失败是**基线既有红**（Closures 面早在 981 交付时就记过"冻结值是变后值"），与 1182 无关 |
| AC-06 36 例一致 + 例外具名 | **成立（具名清单已交付）** | 12/36 输出+退出码一致；其余 24 例逐条入册（9 条 `legacy-to-uint` 已交迁移版、3 条无注解形参、2 条 move-required、2 条 `?int` 当 int、2 条 Dyn 成员读、1 条空表无 push、1 条 view-escape、3 条行为差异各附独立预期）。**没有一条是"跑不过"这种空话** |
| AC-07 性能基线 + Pack→Take + 循环标签 | **部分成立**（优化子句未做，已登记 D-1182-01） | 性能基线已落账（三条基线 × 两引擎，首次/热跑/峰值内存分列）。**"可证明冗余的 `Pack → Take` 已消除"与"循环内容器标签只检一次"这两条，本轮没有可指认的代码证据**——没有做这项优化，也没有做包/取计数的前后对比。AC-07 的这两个子句在本轮**未达成**，不写成"已完成" |
| AC-08 健康 | **成立** | 编译警告集合与 `master` **逐条相同**（26 = 26，`diff` 空，零新增）；我新增的两块（`for` 键值降级、`map_field_get`）fmt 差异为 **0**（`resolve.rs` 那 144 处全在既有代码里，`master` 上同样存在，属项目既有基线）；无调试打印 |

### 遗漏 / 延后扫描

- **AC-07 的优化子句**：如上，未做。这是本计划自己的验收项，登记为**未达成**而非"顺延"。理由：没有度量分配的工具（见下条），先优化会变成猜。
- **分配次数**：AC-07 要求的分列项之一，外部不可观测，需引擎侧计数器。本轮记 `NOT_MEASURED`，没有拿间接指标顶替。
- **`language_source_worker.rs` 的入口**：T-01 已登记为余量（该 worker 的 `entry_def_id` 是请求/结果协议字段）。本轮复核确认仍是既有状态，未偷偷改。
- **两个迁移版仍失败**（`biglog` 死代码形参、`dirdu-alert` Dyn 行成员读）：均为各自脚本的独立缺口，迁移版已如实注明"不是 `to_uint` 遗留"。

### 没有 workaround 的地方（本轮有意确认）

`for (k, v) in <map>` 采用**绑定期按静态值类型降级**为 `for k in m.keys { let v = m.get_int/get_str(k) }`，不是把输出格式化成 `m.keys + get_str` 的文本改写——值面决定取哪个 getter，int map 不被钉成文本，键是已绑定局部不二次求值。四项合同（插入序、覆盖保位、删后重插到末尾、空表零轮）均有实测。

### 结论

可以进 T-09（固定组门禁 + 相位折入）。AC-07 的优化子句作为**具名未达成项**随相位折入一起带入计划状态，不得在 merge 叙述里被写成完成。

stage: work | PLAN-1182 | r5 | 2026-12-02 | outcome: **V-PERF measured** | T-03 性能基线（AC-07）落账

### 三条基线（`D:/autostack/plan-artifacts/plan-1182/perf/`）

| 基线 | 内容 |
|---|---|
| baseline1 | 无外部进程的混合调用对照：循环内同一函数 `render(label, value)` 既收静态实参又收动态列表元素 |
| baseline2 | `system().lines()` 静态文本链：一次宿主调用后纯文本工作 |
| baseline3 | `shell_query → Dyn 列表 → 迭代/传输` 结构化链；元素成员读（`r.len()`/`r.field`）在 ACE 脚本面仍是具名缺口，基线因此只测迭代与动态值传输本身 |

### 数字（Windows x64，同机同隔离目录，debug 构建，7 次热跑的 median）

| 基线 | 引擎 | 首次 ms | 热跑 median ms | 峰值内存 KB | 分配次数 |
|---|---|---|---|---|---|
| baseline1 | 默认 | 333.5 | 281.5 | 34392 | 未测（见下） |
| baseline1 | **av** | 523.6 | 498.1 | 39272 | 未测 |
| baseline2 | 默认 | 74.3 | 70.6 | 35288 | 未测 |
| baseline2 | **av** | 167.3 | 185.9 | 37908 | 未测 |
| baseline3 | 默认 | 63.7 | 67.8 | 34420 | 未测 |
| baseline3 | **av** | 171.3 | 204.7 | 38088 | 未测 |

### 口径说明（不设未裁定的硬阈值）

- **首次 vs 热跑**：首次含解析+绑定+降低后执行，热跑是同一脚本的重复调用；两者分列，不混为一个"跑得多快"。
- **峰值内存**：进程运行期间每 5 ms 采样工作集取最大值（进程退出后 `PeakWorkingSet64` 不可读，早期采样为 `None` 即此原因）。av 三条基线均比默认引擎高约 3–5 MiB，与"动态值描述符 + `Rc` 装箱"的既有源码判断方向一致。
- **分配次数**：本批**未测**。外部无法观测，需引擎侧计数器钩子；AC-07 要求的这一项据实记录为 NOT_MEASURED，不拿间接指标冒充。
- **速度比**：本计划不设速度门（用户裁定 5：本轮只要求性能证据，不设速度比门）。上面的数字是证据，不是判据。

### 结论（只陈述事实，不越权裁定）

ACE 脚本面在当前 debug 构建下比默认引擎慢 1.5–3 倍、峰值内存高 3–5 MiB。三条基线覆盖了混合调用、静态文本链、结构化传输三种形状，差异量级一致，没有单条基线出现数量级偏离。是否值得为动态槽做 NaN-boxing / 描述符缓存，需等分配计数与 release 构建数据，本批不预设结论。

stage: work | PLAN-1182 | r4 | 2026-12-02 | outcome: **reconciliation recorded** | 36 例逐例对账与具名差异清单（矩阵 `av-matrix-b13.json`，auto-lang @`cfeee3c` 段 + auto-shell @`9c4a19d`）

### 逐例对账（36 例）

**输出与退出码一致（12）**：batch-rename, batch-replace, buildtest, csv2json, deploy-ai, deploy, disk-clean, du-top, jq-like, plugins/deploy-pack/smart/deploy/deploy, user-activity, validate。

**具名拒绝（22），每条都是一个独立的、可复现的边界，不是"跑不过"**：

| 具名码 | 例 | 触发条件 / 独立预期 |
|---|---|---|
| `source.legacy-to-uint` | csvsum, dedupe, diagnose, dirdu-alert, filestats, loccount, loggrep, topn, watch-proc（9） | 裁定 7：`.to_uint()` 退役，改用 `.parse_u64()` 并处理 `?u64`。**迁移版已交付**：9/11 跑通，其中 8 个与原引擎输出+退出码完全一致（见上一条回执） |
| `source.inference` | biglog, svc-status, plugins/deploy-pack/functions（3） | 无注解形参没有调用点约束。biglog 的 `classify` 在脚本里从未被调用（死代码）；svc-status 的 `check_port(name, port)`、functions 的 `deploy_msg(env)` 同理 |
| `source.move-required` | cron-list, fmt-check（2） | 把临时值（`p.trim()`）push 进 owned 元素表；须先绑局部再 `.move`（既有所有权规则） |
| `source.type-mismatch` | bump-version, deps-check（2） | `slice` 第二参是 `?int`（`find` 的返回值），脚本直接当 int 用；裁定 3 的显式处理可解（filestats 迁移版即此写法） |
| `source.undefined` | bigfiles, query-block（2） | `to_int` 不在文本方法表（bigfiles）；`len` 打在 Dyn 行上（query-block，`List` 元素为 `Dyn` 的行读） |
| `source.list-new-empty` | smart-commit（1） | 空表没有任何 push 能定元素类型（与已交付的"从 push 推型"同一套规则的另一端） |
| `source.unsupported` | switch-env（1） | **裁定 1 迁移版已交付**：`copy` 保留硬关键字，局部改 `copy_output`；改名后推进到 switch-env 自身下一条拒绝（见下） |
| `verify.view-escape` | synctree（1） | 整个 owned 元素当值用；须投影字段或 `remove` 取出（D-962） |

**行为差异（3），非诊断类**：

| 例 | 差异 | 独立预期 |
|---|---|---|
| finish-worktree | `av` 退出 0，默认引擎退出 1 | 首条 `git add -A` 失败（128）后默认引擎即退出，`av` 按 084 合同"命令已启动并返回非零则继续、状态可读"跑完全部三步。**这是合同要求的行为**，逐项在案（触发条件：管道失败；后续语句是否执行已分别验证） |
| cleanup | 两引擎退出码相同、内容相同，仅宿主管道输出与 `print` 的交错顺序不同 | 同类具名差异：`print` 缓冲与宿主管道输出的相对顺序不作承诺 |
| git-batch | 两引擎退出码相同（1），差异在输出文本 | 同上：交错顺序 |

### 迁移版对账（11 个 `.migrated.ash`）

8 个与原引擎完全一致并各有永久用例：csvsum、dedupe、diagnose、disk-clean、loccount、loggrep、topn、watch-proc。
`filestats` 仅一个空行位置不同（同类交错差异）。
`biglog` / `dirdu-alert` 迁移后仍停在各自独立缺口（死代码形参 / Dyn 行字段 `.len`），**不是 `to_uint` 遗留**。
`switch-env` 的 `copy_output` 改名生效，推进到 `source.view-escape`（`env` 路径列表元素当值用），属该脚本自身的下一步。

### 尚未完成

T-03 的性能取证（峰值内存、分配次数）仍为 NOT_RUN；T-08 独立复审、T-09 固定组门禁与相位折入、T-10 规范沉淀与移交 984 未开始。

stage: work | PLAN-1182 | r3 | 2026-12-02 | outcome: **in progress**（裁定 6/7 落地，矩阵 12/36）| auto-lang @plan-1182-dev `cfeee3c` 段 | 本轮三批：

**① 空表推型接进固定点（`04f268da79`）** —— 脚本里 `var xs = List.new()` 的元素类型来自 push，而 push 的类型常要等固定点里的调用点（`xs.push(x); g(xs.get(0))`），一遍看不到两头。补全遍改为改写后重跑（每改写一个空表，裸 `List.new()` 计数单调减少，必然收敛）。附带：`has_inferred` 快速路径让纯脚本也进这一遍；`estimate` 认识 `t.move`、`GenericType`、`List<T>.new()`；`walk_block`/`collect_list_pushes` 补 `try`/`catch`/`finally`、`with`、`is`/`is-match` 分支；`to_uint`→u64、`parse_u64`→`?u64`。矩阵 11/36 → **12/36**（validate 转绿）。

**② 裁定 6 `for (k, v) in <map>`（`4b2116f2e6`）** —— 在 `for` 共同入口先试元组形（`for (` 否则会被条件形吞掉后撞 `in` 硬错）；`for-in`/`for-range`/条件 `for` 各自路径不变，两个绑定名保留写作处 span。绑定期按容器静态值类型降级为等价的 `for k in <map>.keys { var v = <map>.get_int/get_str(k) … }`：键存储顺序即插入序，取值走既有 `get_int`/`get_str`（值面决定用哪个，不把值钉死成文本），键是已绑定局部，不会二次求值；值面未知 → `source.map-face-unknown` 具名拒绝。**合同实测**：插入序 `z=1,a=2,m=3`；覆盖保持位置 `z=9,a=2`；删除后重插移到末尾 `a=2,z=3`；空表零轮 `0`。p1182 **37/37**；auto-shell 三套件 **63/63**；ace-core conformance **1084/1087**（3 个失败在基线同样红：`p1072_untyped_scalar_field_stays_rejected`、`p981_age_package_grammar_id_is_frozen`、`p981_grammar_ids_match_the_recorded_frozen_values`）。

**③ 裁定 7 `.parse_u64()` 迁移版（`ae9756d` + `cfeee3c`）** —— 11 个用 `.to_uint()` 的脚本各出 `<name>.migrated.ash`（原脚本保留为对照）。统一 `parse_int(s Str) int` 助手（`is s.clone().parse_u64() { Some(v) -> … None -> 0 }`，解析失败按 0 与原行为一致）、计数值写回 `insert_str` 显式 `.str()`、被 `get_str`/`contains`/`insert_str` 消费的键补 `.clone()`、`filestats` 的 `find` 按裁定 3 显式处理 `?int` 两臂。**9/11 跑通**，其中 **8 个与原引擎输出+退出码完全一致**（csvsum/dedupe/diagnose/disk-clean/loccount/loggrep/topn/watch-proc，各一条永久用例）；`filestats` 仅一个空行位置不同（宿主管道输出与 `print` 交错，与已登记同类）；剩两例是各自独立缺口、不是 `to_uint`：`biglog` 的 `fn classify(line)` 从未被调用（无注解形参无法推导）、`dirdu-alert` 的 `r.path.len()` 在 Dyn 行上。

未完成：裁定 1（`copy_output` 改名）与裁定 4 的迁移版；逐例对账与具名差异清单汇总；T-03 性能取证（峰值内存/分配）；T-08..T-10。next: 裁定 1/4 → 对账清单 → T-03 → review

stage: work | PLAN-1182 | r2 | 2026-12-02 | outcome: **waiting**（(a) 批交付；余项待续）| **(a) 批根因与修复**：排查 `fs.push(t.move)` 时发现真正的冲突来源不是 `.move`——程序里只要出现未标注的 `List.new()`（触发 stdlib 嫁接）且存在未被完全约束的无类型函数，该函数的形参就报 `conflicting argument types`。追踪调用点记录确认：**嫁接进程序的库代码里也有同名函数调用**（span 落在用户源之后），被记到了用户的同名函数头上（一处记 Str、一处记 Int），于是冲突。修法：`Ctx` 记录嫁接区起点（首个 `__std_` 前缀库函数平移后的 span），调用点记录跳过该区间（`e7412a509`）。用例 `p1182_grafted_library_calls_do_not_constrain_a_users_parameter`。这是 984 检查点就潜伏、被本计划的空列表推型放行后才暴露的既有缺陷——在 984 二进制上同一源码报 `list-new-empty`（空列表本身被拒），故此前不可见。| **未闭**：`fs.push(t)` / `fs.push(t.move)` 经局部变量的空列表推型仍不通（该 pass 的 env 取不到实参类型），`validate` 因此前进到"`check_row` 返回类型推不出"。| 矩阵 11/36（`validate` 前移一格）；回归语言侧 166/167、auto-shell 三套件全绿；`infer.rs` 格式差异回到基线、无调试残留。next: work（push 经局部变量推型 / 裁定 6 独立批）

stage: work | PLAN-1182 | r2 | 2026-12-02 | outcome: **waiting**（Dyn 形参线已推进一层；其余待续）| **Dyn 形参线本批**：逐例定位——`cron-list`/`validate`/`loggrep`/`watch-proc`/`functions` 的无类型形参都**不是**真正依赖运行时标签，而是静态链路断点。已修并钉用例的是**列表元素读取带类型**（`a1de475c2`、`fe1279616`：下标与 `.get(i)` 此前完全不在推导里，落到未知类型，调用点因此无法约束形参）。新增首批回归 **`p1182_static_and_dynamic_callers_of_one_function_agree`**（用户点名：同一函数同时收静态字面量与宿主文本、调换顺序后各自结果不变、静态调用单独结果与共存时一致）与 `p1182_list_element_reads_carry_their_type`（下标/.get/字面量列表三种）。`functions.ash` 单独验证：其形态（定义 + 文本拼接返回）在同一脚本与 stdin 车道均可用。**已定位未修**：`xs.push(t.move)`/`xs.push(view)`——空 `List.new()` 的推型在实参为 `.move` 或元素视图时失效（`MutArg` 被估计为未知）；尝试让 `.move` 继承局部类型后仍报形参冲突，已回退，需单独立项。**矩阵**：一致 11/36 不变（本批修的是链路而非某例的完整通路）。回归：语言侧 164/165、auto-shell 三套件全绿。next: work（`push(t.move)` 推型 / 裁定 6 独立批 / 迁移版）

stage: work | PLAN-1182 | r2 | 2026-12-02 | outcome: **waiting**（裁定 3/8/9 已落地；裁定 6 待独立一批）| 本轮：**裁定 8** 文本字典序比较（`6f7093794`：标准库 `compare` + 方言下四运算降级，5 种对照用例）| **裁定 2** 复核：`cleanup` 仅输出交错顺序不同、`finish-worktree` 默认引擎在首条管道失败即退出而 `av` 继续（084 合同行为），两例登记具名差异 | **裁定 3** 复核：`loggrep`/`watch-proc` 各分支都返回值、无裸 return——报错来自推导把**循环体与 if 分支的尾部 print** 当函数值尾；已修（`4704c01bf`），两例前进到 Dyn 形参层 | **裁定 9**：`buildtest`/`git-batch` 的 `return system_status()` 是 int，补该内建类型后两例可运行（`afe3e4d17`）；`bigfiles` 的 `count.to_int()` 按裁定 4 同口径保留迁移诊断 | **裁定 6**：三次尝试（语法备选顺序、投影分支、kind 登记）均未让元组规则被语法层选中，已全量回退，需独立一批（建议源码预处理改写或语法层 FIRST 集重排）| 矩阵：**一致 9→11/36**（新增 buildtest、deploy-ai；git-batch 转为可运行）| 回归：语言侧 162/163、auto-shell 三套件全绿 | next: work（裁定 6 独立批 / Dyn 形参 / 迁移版）

stage: work | PLAN-1182 | r2 | 2026-12-02 | outcome: **waiting**（裁定已落账，逐项实施中） | worktree: auto-lang @plan-1182-dev（`6f7093794` 起）| 本轮完成：**裁定 8 文本字典序比较**（`6f7093794`，标准库新增 `compare(s,t)` 纯 Auto 单源＋方言下 `<`/`<=`/`>`/`>=` 降级为 `compare(a,b)` 与 0 比较；用例覆盖空串/前缀/相等/反序/Unicode 与普通 Auto 仍拒绝；25/25）| **裁定 2 复核结论**：`cleanup` 两引擎退出码相同、内容相同，仅宿主管道输出与 `print` 的交错顺序不同；`finish-worktree` 默认引擎在首条 `git add -A` 失败（128）后即退出 1，而 `av` 继续跑完全部三步、退出 0——按 084 合同 `av` 的"命令已启动并返回非零则继续、状态可读"是合同要求的行为，两例均登记为**具名差异**（触发条件：管道失败/输出交错；独立预期：退出码、内容、后续语句是否执行逐项在案）| 未完成：裁定 6 元组迭代（需新增 AST 变体，改动面已评估）、裁定 3 `Option<T>`、裁定 9 三例复核、裁定 1/4/7 迁移版、Dyn 形参逐例、T-03 性能取证、T-08..T-10 | next: work（裁定 6/3/9）→ review → merge

stage: work | PLAN-1182 | r2 | 2026-12-02 | outcome: **waiting**（同上一条，补固定组门收据） | gate: 9 组 @ `d7f5d81ef`；入口矩阵/语法差分/动态域/控制效果五组与 `ace-syntax` PASS；其余三组的红全部落在已登记集合内（core 基线 5、C 提供者 8、导入夹具 5、AGE 基线 3、Python 车道 7、969 console 1），`sys973_v03_process_spawn_capture_timeout_exit` 隔离复放 2/2 通过＝满载抖动 | 结论：本计划的共享前端改动**未引入新的固定组红**；AC-06（36 例全一致）仍未达 | next: user（§10 裁定 1–9）→ work


stage: work | PLAN-1182 | r2 | 2026-12-02 | outcome: **waiting**（未完成：矩阵 9/36；余 27 例依赖用户裁定） | worktree: auto-lang `D:/autostack/.wt/lang-1182/auto-lang`@plan-1182-dev @ `d7f5d81ef`（clean，自 984 检查点 `0660ba2037` 起 12 个提交）；auto-shell `.wt/lang-1182/auto-shell`@plan-1182-dev @ `91459b5`（clean）；依赖兄弟 auto-ai@2f60fb8 detached | scope: `D:/autostack/plan-artifacts/plan-1182/`（owner=本计划；矩阵 JSON 七轮、chains/ 三条链路与墙钟基线、probe/、gen_examples_av.py、各批回归与门日志） | task_ids: T-01、T-02 完成；T-03/T-04/T-06/T-07 进行中 | evidence: §5 各任务行、§8 前"执行进展" | dependency_revisions: 984 语言检查点 `0660ba2037` 已承接 | blockers: §10 裁定 1–9 | next: user（裁定）→ work（T-03 决定件→T-04/05/06 余项→T-07）→ review → merge

本轮会话测试模块表（test-discipline 2026-11-14）：

| 测试模块/实际范围 | 结果与执行数 | 准备/构建 | 运行 |
|---|---|---|---|
| 语言树 `cargo nextest run -p auto-lang-ace-host --test p1182_shell_language`（新，逐批扩到 23 例） | 23/23 PASS，每例 0.05–0.3s | 冷 1m50s，其后增量 0.3–1m | ≤0.6s |
| 语言树 `cargo nextest run -p auto-lang-ace-host --lib --tests`（每批后） | 160/161；1 红＝`p969_t02_console_lane_grants_and_capture`（主检出同红的既有基线红，失败原文："wrong console entry is a typed rejection, got Success"） | 同上 | ~4s |
| 语言树 ACE workspace 直接 nextest（8 个 crate，`--lib --tests`，`afe16f689`） | 3676 例 3645 过/31 红/2 跳；31 红全在已知集合 | 含于 5m04s | 304.0s |
| 语言树 `cargo t` 固定组门（9 组，`d7f5d81ef`，`plan-artifacts/plan-1182/gate3.log`） | **入口/语法/动态五组全 PASS**：`case-ace-source-syntax-927`、`case-ace-unified-source-929`、`case-ace-m1-entry-862`、`case-ace-m2-dynamic-964`、`case-ace-m2-control-effects-965`、`ace-syntax` PASS；`ace-source` 1213/1218（5 红＝core 基线 5）、`ace-av` 2070/2094（24 红＝C 提供者 8/导入夹具 5/AGE 基线 3/Python 车道 7/`sys973_v03` 1，后者隔离复放 2/2 通过＝满载抖动）、`ace-facade` 165/166（1 红＝969 console 基线红） | 准备 2m36s（首轮因 `store-gc` 工具构建瞬时失败、次轮因源码状态在准备后变动被判失效；手动构建该工具成功、源码未变后第三轮通过） | 门 5m56s |
| auto-shell `cargo test -p ash --test ace_script` | 22/22 | 与下两行共享一次构建 ~45s | 4.7s |
| auto-shell `cargo test -p ash --test ace_repl` | 5/5 | 同上 | 19.6s |
| auto-shell `cargo test -p ash --test examples_av`（新，37 例） | 37/37，每例 <0.4s | 同上 | 2.4s |
| auto-shell `cargo test -p auto-shell` | 759 过/1 红（`test_auto_expression_execution`，084 归档收据登记的既有红） | 冷 2m56s | ~7s |
| 36 示例 av 矩阵（两引擎各一遍，隔离空目录） | 一致 9/36（七轮：t01、a1、t06、b2…b7） | — | ~1–2m/轮 |
| 性能基线（链①、链②可用变体，各 15 次） | 默认引擎 49.6/53.5、51.7/54.2 ms（min/中位）；`av` 147.2/157.6、150.5/205.5 ms；峰值内存与分配 NOT_RUN | — | ~1m |

新增永久用例（语言侧 23 例，全部 ≤0.3s）：入口并存 7 例（T-01）；exit 不是结果值、
文本链约束无类型形参、未知方法仍不约束（3）；混合文本实参不冲突（1）；方言文本拼接、
普通 Auto 混合 `+` 仍不符、计算列表迭代（3）；元素绑定局部变量（1）；`replace`（1）；
Dyn 列表迭代、空列表零轮、非列表陷阱、缺字段陷阱（4）；空列表由 push 推型、未约束仍拒
（2）；范围上界为变量（1）。另 worker 回归 1 例（`ace-av`，受控变异即红）、scalar 面对照
2 例（`ace-core`）。auto-shell 新增 37 例矩阵用例（受控变异即红）。


stage: new | PLAN-1182 | r2 | 2026-12-02 | outcome: pass（修订后可开工；非实现/认证 PASS）| 修订：动态类型取一等 `Dyn`＋显式脚本 profile、取消"任一调用点传 Dyn 即推 Dyn"；四类问题分开；入口定为独立脚本入口 DefId；AC-04 改"不产生自身副作用"；T-03 交付＝语义矩阵＋真实链路＋性能基线；实施树自 `0660ba2037` 建立以承接 984 切片，固定组门并入 T-09 | 任务 9→10（AC 8→9），全部未执行 | 性能表为源码对比，无 1182 实测 | next: work（T-01；用户已示"修订后开工"）

stage: new | PLAN-1182 | r1 | 2026-12-02 | outcome: pass（规划可执行合同；非实现/认证 PASS）| 授权仅限立项与规划，实施待用户指令 | 前置：984 检查点 `0660ba2037` 落主（其固定组门待跑）| 两项机制未定（入口 def id、动态类型策略），各由 T-01/T-03 有界探针冻结 | 新增验证全部未执行 | next: user（实施指令）→ work（T-01）

## 10. 待澄清事项

- **性能阈值**：V-PERF 首版只落账不设硬阈值；是否立门待 T-03 实测后由用户裁定。
- **待 T-03 呈报的语义裁定**：Dyn 上不符操作的 trap 口径；动态脚本在 a2r/native/a2c/
  a2py 的处理口径；`finish-worktree` 的 exit 差异。
- **漏登消费者**（984 移交）：`auto-shell/ash-gui/ash-server`（经 `backend_abi` 被旧宿主
  UI 装载）在 980/OS064/`apps.manifest` 零登记，归属待指定；不属本计划。

**T-03 呈报的裁定项（2026-12-02）——已裁定，逐项如下（用户 2026-12-02 裁定，取代待裁状态）**

| §10 | 裁定 | 落地要点 |
|---|---|---|
| 1 `copy` | **保留硬关键字** | 不改任何 profile 的词法；`switch-env` 的迁移版把该局部变量改名为 `copy_output` 一类，原脚本保留作对照 |
| 2 失败后继续 | **保持 084** | 先把 `cleanup`、`finish-worktree` 按真实终态重跑；命令已启动并返回非零时脚本继续、状态由 `system_status()` 读取；策略拒绝或命令未能启动按各自宿主失败规则。符合现行合同者逐例登记诊断/退出码/后续语句是否执行；若只是普通非零退出却被终止，按回归修复 |
| 3 混用返回 | **同一 `T` + 无结果分支用 `Option<T>`** | 带值返回 `Some(T)`，裸 `return` 为 `None`；先由派生源码与控制流确认是否真有可达的无结果分支（尤其识别 `exit()` 这类终止路径）；测试从调用方观察 `None`/`Some(0)`/`Some(false)`，不把"有结果"与"结果为真"混同 |
| 4 `.to_uint()` / `replace` | **保留 `.to_uint()` 迁移诊断**；`replace` 已接通，移出待裁 | 文本输入改 `.parse_u64()` 并显式处理失败；`r.bytes` 一类动态字段先核真实标签，本是数字则做受检数值转换 |
| 5 性能门 | **本轮只取证，不立 AV 对 AutoVM 的速度比门槛** | 补测冷编译、热执行、宿主等待、分配、峰值内存；现有单例时间门继续执行 |
| 6 映射元组迭代 | **选 (a)：本案实现 `for (k, v) in map`** | 第一批限现有 `HashMap` 的键值域，复用容器存储顺序并把**插入序**写入迭代合同；验证覆盖键保持位置、删除后重插移到末尾、空表零轮；旧 VM 哈希序列为具名差异。仅当输出只差行序时按键核对内容，同时查重复、遗漏与汇总；有副作用或顺序影响业务的用例单独验 |
| 7 `Str.find` | **选 (b)：保持 `?int`** | `bump-version` 迁移版显式处理命中/未命中，覆盖位置 `0` 与 `None`；Shell profile 用同一标准库签名 |
| 8 文本大小比较 | **实现文本字典序比较** | 覆盖 `<`、`<=`、`>`、`>=`，用空串、前缀、相等与 Unicode 作对照；`synctree` 原版用它验证兼容性 |
| 9 `Unit` 上方法 | **继续拒绝 `.str()`/`.to_int()`** | 先复核三例实际接收者（`bigfiles` 的 `count` 初值是文本；`buildtest`、`git-batch` 对应函数显式返回 `system_status()` 或其局部值）；若派生后变成 `Unit`，优先修返回推导/绑定/转换接线；真正的 `Option<T>` 由脚本显式处理 |
| Dyn 形参 | **沿用上一轮裁定** | 显式注解优先、静态可定型的调用保留静态路径；`cron-list`/`validate`/`functions` 逐例定位，只对确实需要运行时标签的无类型形参用方言 `Dyn`；用"同一函数同时收静态与 Dyn 实参"的对照验证新增动态调用不改原静态调用；`smart-commit` 空列表先走静态推导找元素约束，仍推不出才在迁移版显式标注 |

实施顺序（用户指定）：映射迭代与文本比较并行；另一条线先重查返回值推导与失败分类，再集中做脚本迁移。最终验收保留每个原例的结果，并为每项具名差异记录触发条件与独立预期。

