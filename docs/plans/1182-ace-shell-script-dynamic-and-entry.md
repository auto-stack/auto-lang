---
plan_id: PLAN-1182
status: drafting
feature_name: Auto语言面shell脚本动态类型与入口并存
author: [ZCode]
created_at: 2026-12-02
updated_at: 2026-12-02
plan_revision: 1
current_step: 0
total_steps: 9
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
使 auto-shell 的 36 个原示例脚本在 `av` 车道上按默认引擎的输出运行。本次仅起草，未实施。

## 1. 目标

- Auto 语言面上，声明的 `fn main` 与顶层语句序列可并存：顶层语句是入口，`fn main`
  是普通函数（`fn main() { … }\n\nmain()` 惯用法成立）；仅有声明、无顶层语句时 `fn main`
  仍是入口（现行行为不变）。
- Auto 语言面上，shell 脚本的动态类型形态可运行：无类型参数接收 Dyn 实参、同一函数内
  无值 `return` 与带值 `return` 混用、对 Dyn 值迭代、把 int 实参传给文本形位。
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

**授权**：用户裁定如§0——立项与本合同的规划已授权；**实施、建树、合入未获指令**，须用户
明确后续行（`/auto-plan:work` 或 `/goal`）。不授权改其他 profile、阈值或验收口径。

**前置**：PLAN-984 B-SHELL 的语言检查点 **`0660ba2037`**（`plan-984-dev`，未合入：无值
`return` 与 `while` 进入 Auto 面）——本计划在其上续做；该提交的固定组并集门与 phase fold
由 984 负责（见 984 §9）。**本计划开工前须它已落主**，否则本计划树先承接该提交。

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
- **语法身份纪律**（984 实测）：新规则定义若插在既有规则之间，14 个冻结 profile 的语法
  ID 全部漂移；置于规则区段末尾则除 Auto 外逐字节不变。
  `p981_grammar_ids_match_the_recorded_frozen_values` 在 master 上本就红（4 个 profile 的
  记录值未重基线），非本线引入。

## 5. 详细设计

### A. 入口并存（T-01/T-02）

合同：Auto 面上脚本项与声明的 `fn main` 并存时，**脚本项是入口，`main` 是普通函数**；
不再出 `source.duplicate`/`source.entry-ambiguous`。仅声明无语句＝入口为 `main`（不变）。
两个同名函数需各自的 def id——车道与降级入口现写死 `d_main`（`shell_bridge.rs`
`lower_checked_auto_language(…, "d_main", 0)` 与 `AceRequest.entry_def_id`）。**机制未定**，
T-01 用有界探针比较后冻结：(i) 脚本项取独立于名字的入口 def id、车道按角色取入口；
(ii) 并存时给声明函数换内部名并同步改写调用点。判据：诊断里的名字与行号保持用户原文；
`fn main() int` 带结果类型的声明在并存时按普通函数处理；其他 profile 的入口矩阵用例
（`case-ace-m1-entry-862`）不变。

### B. 动态类型（T-03…T-06）

目标形态与最小复现：

| 形态 | 最小复现 | 现状 |
|---|---|---|
| 无类型参数接 Dyn 实参 | Dyn 源作实参调用 `fn run(m) {…}`（`buildtest` 的 `build(mode)`） | `source.inference`：no call site constrains it |
| 无值与带值返回混用 | `fn f(n int) { if n == 0 { return }\nreturn n }` | `source.inference`：bInt vs bVoid |
| Dyn 迭代 | `for d in system(…).lines()`；`for d in > ls …` | `source.iterate-scrutinee` |
| int 实参进文本形位 | `system(7)`（`deploy`） | `source.shell-host-argument`：no overload for (i32) |
| `main` 返回类型推不出 | `bigfiles` 等 | `source.inference` |

**策略未定**，T-03 先做全路径可行性探针并交决定件：(a) 把 Dyn 作为 Auto 面一等结果类型
——任一调用点传 Dyn 则无类型参数取 Dyn，Dyn 上的操作运行期按标签分派、不符＝具名 trap
（复用 964 `DynType`/`DYN_TAKE`）；(b) 给 shell 车道整段函数的动态层。探针须在最长链
（示例脚本→回调→迭代→打印）上走通，并给出两种方案对各消费后端（a2r/native/a2c/a2py）
的影响。语义以默认引擎为对照、以语言规范为准：旧引擎与规范冲突处**具名裁定后登记**，
不静默改 expected（984 已确认的规范差异：`try/catch` 不接陷阱；`--read-only` 下被拒
命令 av exit 1 且后续不执行、默认引擎 exit 0 继续）。不从 Rust 默认行为猜 Auto 语义。

### 具体输入与独立预期

原件 `auto-shell/examples/batch-rename/batch-rename.ash` 等 36 份（逐个，不截断）。独立
预期＝同机同隔离目录下默认引擎的 exit/stdout/落盘文件（调查对照）＋人工可核的语义预期
（例：`batch-rename` 无参时打印两行用法、exit 1）。矩阵脚本沿 984 scope 的
`av-matrix-probe.py` 形态，T-07 固化为 auto-shell 永久用例。

### 规范增量

| delta_id | add/modify/retire | docs/specs target | before/after rule | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/source-entry-unit.md | 并存＝`source.entry-ambiguous`→Auto 语言面例外：并存时脚本项为入口、`main` 为普通函数；其余 profile 不变 | 用户裁定两者均支持 | AC-01、AC-02 |
| SD-02 | add | docs/specs/ace-migration/shell-script-dynamic.md | 仅 964 显式前门→Auto 面动态形态的已验语义、具名 trap 与其他后端口径 | 用户裁定 shell 脚本支持动态类型 | AC-03…AC-05 |
| SD-03 | modify | docs/specs/ace-migration/shell-script-dynamic.md | 仅能力→36 原脚本的具名差异清单（逐条附规范依据） | 不以清单缩验收 | AC-06 |
| SD-04 | modify | auto-shell `docs/specs/script-runtime.md` §7 | 方言子集表→并入本计划交付的形态（跨仓指针，owner auto-shell） | 单一知识源 | AC-06 |

## 6. 测试设计

全部命令**未执行**。语言侧用 `cargo t <固定组>`（名取自 `cargo t --list`）；实施在专属树
`D:/autostack/.wt/lang-1182/auto-lang`，auto-shell 兄弟树同组。

| Case | AC | 入口 | 独立判据 |
|---|---|---|---|
| V-ENTRY | AC-01/02 | `cargo nextest run -p auto-lang-ace-host --test p1182_shell_language`；`cargo t case-ace-m1-entry-862 ace-facade` | `fn main(){…}\nmain()` 运行；仅声明时 `main` 仍为入口；顶层语句在声明前后均按序执行；诊断含用户原函数名与行号；entry-unit 面仍 `source.entry-ambiguous` |
| V-DYN | AC-03/04/05 | 同上＋`cargo t case-ace-m2-dynamic-964 case-ace-m2-control-effects-965` | 上表五形态各有正例与非法近邻（标签不符＝具名 trap、零部分输出）；一条失败后合法近邻仍运行 |
| V-MATRIX | AC-06 | auto-shell：`cargo test --manifest-path ash/Cargo.toml -p ash --test examples_av`（新）；`--test ace_script`、`--test ace_repl`；`-p auto-shell` | 36 例逐个与默认引擎比对；不在具名清单内的不一致＝红；删任一清单条目或改错预期＝红 |
| V-GRAMMAR | AC-05 | `cargo t case-ace-source-syntax-927 case-ace-unified-source-929 ace-source ace-syntax ace-av` | 除 Auto 外各 profile 语法 ID 与改前逐字节一致；基线既有红具名分列 |

不变量与判别力：入口并存须由"`fn main`+语句运行、仅声明仍入口、entry-unit 面仍拒"三例
共同区分"一律放行"与"一律拒绝"两种错实现；Dyn 须由"合法近邻通过、不符 trap 且无部分
输出"区分"静默按零处理"。复审角色：独立上下文复审（非实施会话自评），`review_scope:
final`。覆盖边界：Windows x64；Linux 腿归专用环境。

## 7. 验收标准

| ID | owner_stage | 可观察标准 | 验证 |
|---|---|---|---|
| AC-01 | work | Auto 面并存：脚本项为入口、`fn main` 为普通函数，惯用法成立 | V-ENTRY |
| AC-02 | work | 仅声明时入口不变；其他 profile 入口矩阵不变；诊断保持用户原名/行号 | V-ENTRY |
| AC-03 | work | 无类型参数接 Dyn、混用返回、Dyn 迭代、int→文本形位可运行且语义按 T-03 冻结 | V-DYN |
| AC-04 | work | Dyn 上不符操作＝具名 trap、零部分输出；其他后端口径已定并具名 | V-DYN |
| AC-05 | work | 非 Auto profile 行为与语法 ID 不变 | V-GRAMMAR |
| AC-06 | work | 36 原示例在 av 上与默认引擎一致，例外仅在具名清单且各有规范依据 | V-MATRIX |
| AC-07 | review | 独立复审逐项核 AC、反例判别力、健康（零新增警告/fmt/无调试打印） | T-08 |
| AC-08 | merge | Spec 增量落盘、交接 984（repo/SHA/接口/矩阵收据） | T-09 |

## 8. 执行步骤

当前共 9 任务，0 完成。开工前在当前 harness 登记任务 ID。先核 §4 前置（984 检查点已
落主，或本树承接）。

- [ ] **T-01 入口并存探针与冻结**：work｜AC-01/02｜有界比较§5A 的 (i)/(ii)，在
  `cst/project.rs`/`resolve.rs`/`shell_bridge.rs` 真调用上出决定件（def id 规则、对
  `AceRequest.entry_def_id` 的影响），冻结最小正例/非法近邻/恢复链。
- [ ] **T-02 入口并存实现**：work｜AC-01/02｜按 T-01 决定实现；永久用例
  `crates/auto-lang-ace-host/tests/p1182_shell_language.rs`（新）；回放
  `case-ace-m1-entry-862` 与 984 的 `p984_shell_dialect`。
- [ ] **T-03 动态类型可行性探针与冻结**：work｜AC-03/04｜§5B 五形态各一条最小复现，
  在最长链上比较 (a)/(b)，交决定件：Dyn 的来源与传播规则、trap 命名、其他后端的具名
  拒绝口径、与 964 动态域的边界。未决语义（旧引擎 vs 规范）列具名裁定项交用户。
- [ ] **T-04 Dyn 参数与调用点推导**：work｜AC-03｜`infer.rs` 无类型参数在 Dyn 实参下的
  取型与冲突规则；正反例入 `p1182_shell_language`。
- [ ] **T-05 混用返回**：work｜AC-03｜同一函数内无值/带值返回的语义按 T-03 冻结实现；
  984 的混用冲突用例按新合同改写并在§9保留旧断言。
- [ ] **T-06 Dyn 迭代与实参转换**：work｜AC-03/04｜`for … in` 对 Dyn 列表、int 实参进
  文本形位的转换/trap 口径；正反例。
- [ ] **T-07 余下缺口分诊与矩阵用例**：work｜AC-06｜定位 8 例被误标的解析错误与
  `finish-worktree` 行为差异；可闭合者并入 T-04…T-06，属规范差异者入具名清单；
  auto-shell 新增 `examples_av`（36 例逐个比对，每例 ≤10s）。
- [ ] **T-08 独立复审**：review｜AC-06/07｜停写后在同一树上独立核 AC/反例判别力/健康。
- [ ] **T-09 Spec 沉淀与交接**：merge｜AC-08｜落 SD-01…04，绑定 revision/SHA/矩阵收据
  交 984 B-SHELL；清树前 `wt-guard.ps1` clean。

## 9. 复审记录

stage: new | PLAN-1182 | r1 | 2026-12-02 | outcome: pass（规划可执行合同；非实现/认证 PASS）| 授权仅限立项与规划，实施待用户指令 | 前置：984 检查点 `0660ba2037` 落主（其固定组门待跑）| 两项机制未定（入口 def id、动态类型策略），各由 T-01/T-03 有界探针冻结 | 新增验证全部未执行 | next: user（实施指令）→ work（T-01）

## 10. 待澄清事项

- **实施指令**：用户裁定为"独立立项，984 等待"，未含实施指令；以 `/goal 完成计划1182`
  或 `/auto-plan:work` 续行。
- **前置落主**：984 的 `0660ba2037` 需先过固定组并集门并 phase fold（磁盘充裕时重备），
  或由本计划树承接该提交——T-01 开工时核。
- **待 T-03 呈报的语义裁定**：Dyn 上不符操作的 trap 口径；动态脚本在 a2r/native/a2c/
  a2py 的处理口径；`finish-worktree` 的 exit 差异。
- **漏登消费者**（984 移交）：`auto-shell/ash-gui/ash-server`（经 `backend_abi` 被旧宿主
  UI 装载）在 980/OS064/`apps.manifest` 零登记，归属待指定；不属本计划。
