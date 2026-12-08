---
plan_id: PLAN-1299
status: drafting
feature_name: postfix-wait-syntax-convergence
author: []
created_at: 2026-12-08
updated_at: 2026-12-08
plan_revision: 1

# /auto-plan:review 结束时填写。
supersedes_spec_components: []
new_spec_components: []
touched_goals: []

affects:
  - auto-lang/frontend
  - auto-lang/vm
  - auto-syntax
  - ace-migration
  - auto-av
  - auto-ac
  - auto-a2r
  - auto-acc
current_step: 0
total_steps: 7
---

# [PLAN-1299] Auto 异步等待语法收敛到 `.wait`

## 0. 变更摘要

2026-12-08 r1 根据用户确认的语法，将等待 Future 的 Auto 源码统一为 `let id = f.wait`，迁移前缀 `await f` 和后缀 `f.await`。收口编译器、规范、示例和测试。等待尚未完成的 Future 时挂起当前执行链，其他就绪链继续执行，结果就绪后恢复原链。当前阶段交付计划草案。

## 1. 目标

- 普通 Auto、调度 profile、AGE 和仍在使用的旧版 Auto 入口采用一致的等待写法。迁移 AAC 自举源码及其语法消费者。
- 所有原本支持等待的路径保留结果类型、错误传播、求值顺序、挂起与恢复、取消及资源终态。各后端继续遵守既有支持范围。
- 面向用户的语法与示例、库及生成的 Auto 源、测试的输入与预期一并收口。对两种旧写法给出指向 `.wait` 的源码诊断。

## 2. 架构方案

ACE 以 [共享语法规则](../../experimental/ace/grammars/auto-source.at) 为入口，CST 投影、类型检查和降级接入现有等待操作。AAC 同步消费使用新规则生成的语法数据及新等待节点。旧版 Auto 的词法、Pratt 表达式和场景入口接入原有等待 AST、AutoVM 挂起指令及转译器。AV、AC 和转译后端继续使用各自已有的调度与宿主机制，沿现有身份机制区分新旧语法产物。

## 3. 技术栈

Rust、ACE Atom grammar/CST、AAC 自举 Auto 源、旧版 Auto lexer/Parser、Checked HIR/MIR/ABC、AutoVM、现有 AC/AV/A2X 运行路径、AutoDown TestCase 和 `cargo t` 固定组。

## 4. 需求分析与背景调查

- 语义基线见 [仓库总览](../specs/overview.md)、[并发设计](../design/12-concurrency.md) 和 [M2 设计](../design/55-ace-m2-complete-language-and-product-replacement.md)。[Plan 124](archive/124-async-future-await.md) 交付旧版 `.await`。[Plan 968](archive/968-ace-m2-scheduler.md) 引入 ACE 调度 profile 的前缀形式。[Plan 1090](archive/1090-av-parity-tasks-async-and-actors.md) 将两种拼写接入普通 AV。[Plan 1067](archive/1067-ace-ac-native-async-and-task-parity.md) 记录原生调度和支持边界。[中英文语法页](../syntax.cn.md) 还列有较早的前缀 `wait` 草案，现行教程也使用旧拼写。2026-12-08 的用户要求以属性关键字 `.wait` 统一等待源码。
- 基线 `auto-lang@c5e7c1606e`。起草前使用本地已有 `av-worker case-serve` 的普通 AV recipe 对照同一个 `Future<int>`。前缀与后缀 `await` 均返回 `42`，`f.wait` 在绑定阶段按普通字段访问报 `source.type-mismatch`。此观察为迁移前证据，实施阶段须用当前 worktree 构建的产物复核。
- 主要生产者包括 `experimental/ace/grammars/auto-source.at`、`experimental/ace/crates/core/src/source/cst/{project,kinds}.rs`、`source/sched_desugar.rs`、`experimental/ace/aac/semantics/desugar_sched.at`，以及 `crates/auto-lex/src/token.rs`、`crates/auto-lang-core/src/parser/{expressions,scenario}.rs` 和 Rust 转回 Auto 的 `crates/auto-lang-core/src/trans/r2a.rs`。在 Windows 上核验已有路径。Linux 相关验证归专用 Linux 环境，Windows 不运行 Linux 或 WSL 腿。
- 已定位 `docs/tour/ch11-async/`、`examples/async_showcase.at`、常规语言/调度用例，以及 `auto-ui@188c1589` 的 015、019、021、022、023、025、029、031 示例中的 Auto 源使用旧拼写。025 的 `system_snapshot().await` 与 `kill_process(target).await` 是组件到宿主异步调用的代表。Plan 1007/1009/1010、1143、1277 等在途的异步语料及生成模板按 T-01 核定实际作者和联动顺序，保持各 Plan 的已有任务与证据。
- 本轮授权创建 Plan。后续经确认，在语言仓实施编译器、规范、示例和测试，并在 `auto-ui` 同组 worktree 迁移受影响的现用示例及其直接生成入口。T-01 对其他伴随仓进行只读盘点，发现需要额外写入的仓库时在实施前确认范围。

## 5. 详细设计

1. 将 `expr.wait` 识别为 Auto 的等待属性关键字，在已有允许挂起的位置，把 `Future<T>`（`~T`）的完成结果取为 `T`。接收表达式只求值一次，后缀优先级与既有点式链相容，例如 `task.ask(msg).wait.?`、`(make_future()).wait`。保留现有 `go`、`~T`、`~{}`、结果链及 AGE 的受检上下文规则。
2. `wait` 在等待属性位置按上下文识别。现有函数名 `wait`、普通字段和方法继续按既有名字解析规则工作，例如 `wait("borrowed").wait` 中只有点后的部分是等待。保留已合法的普通 `obj.wait()` 调用。对无法合法解析为成员的非 Future 操作数给出具名错误。前缀 `await expr` 和等待后缀 `expr.await` 均在源码阶段拒绝，诊断标出旧写法并提示 `expr.wait`。迁移后的正例保留原输入形状及行为判据。
3. 等待时已就绪的 Future 沿原快速路径交付结果。未就绪则保存当前链的续跑状态并交回调度器，其他就绪链继续执行，完成或取消后沿原规则唤醒并交付单一终态。保留 mailbox 背压、错误/取消、迟到或重复完成、跨挂起的 owned 值和退出清理。保留内部等待操作及编号，例如 `ExprKind::Await`、`SCHED_AWAIT`、`__sched_await`，以及各目标语言自己的异步语法和宿主接口。
4. 迁移可执行 Auto 源、内嵌 Auto 夹具、stdlib、模板、教程及生成的 Auto 输出。逐条确认搜索结果的语言和活跃用途。Rust/JS/Python/GDScript 等目标侧的合法 `await` 继续由其后端生成，相应金样按目标语言验证。归档 Plan、真正冻结的历史样本、迁移说明和旧语法负例允许引用旧拼写；仍作为当前正例执行的源按实际用途迁移。命中标准库、编译器自举、生成器或外仓示例时，按真实生产和消费路径收口。
5. 按仓库已有生成流程刷新 AAC 嵌入语法和受影响 profile 指纹。实际验证旧语法缓存身份隔离及同进程增量重解析，确保对旧文本的成功解析不会通过缓存复用到新前门。可复用的已验证 IR/ABC 继续走现有装载版本和验证规则。

### 规范增量

| ID | 路径 | 当前 → 交付条款 | 验收 |
|---|---|---|---|
| SD-01 | `docs/specs/ace-migration/m2-scheduler.md`、`docs/specs/auto-av/language-parity.md` | 当前多个 profile 接受前缀或后缀 `await`。等待 Future 的源码统一为 `.wait`，两种旧写法给出迁移诊断。所等待的链挂起，其他就绪链继续执行，结果或错误按原规则恢复。 | AC-01、AC-02 |
| SD-02 | `docs/specs/auto-lang/vm/design/concurrency.md`、`docs/specs/auto-ac/native-async-scheduler.md` | 旧 VM 与原生调度文档在源码示例和支持表使用 `await`。统一到 `.wait` 并保留 VM/AC 的现有上下文、类型域、错误和平台边界。 | AC-01～AC-03 |
| SD-03 | `docs/specs/auto-syntax/grammar-contract.md`、`docs/specs/auto-ac/component-loadable-module.md` | 公共规则和 AGE 文档把 `.await` 接到既有等待或受检取值操作。迁移到同一个等待属性拼写，按既有语法内容身份隔离，并保留 AGE 对当前接入路径的具体描述。 | AC-01、AC-03 |

文档同步目标为 [并发设计](../design/12-concurrency.md)、[AGE 异步设计](../design/61-age-ui-async-and-viewport-query.md)、`docs/design/10-language-syntax.md`、中英文语法页、Tour 第 11 章和相关教程。将旧前缀 `wait` 草案类示例校订到实际有支持的语法。M2 路线保留已有里程碑定义，当前能力表或读者可执行示例出现旧拼写时同步校订。

## 6. 测试设计

下列为实施期验证，起草阶段尚未执行。固定组选自 `scripts/test-groups.toml`，T-01 确认实际成员、平台和受影响的消费者并登记最终并集。

| 用例 | 验收 | 路径及判据 |
|---|---|---|
| V-01 正例与类型 | AC-01 | 由普通 Auto 和旧 parser 编译 `work(41).wait` 并取到 `42`，验证局部 Future、括号、调用/结果链和接收者单次求值。覆盖现有 AGE、AAC 语法入口，以及普通 `wait(...)`、字段和方法的合法对照。 |
| V-02 负例与诊断 | AC-01、AC-03 | 在实际接受过旧写法的 ACE profile 分别提交含 `await f` 和 `f.await` 的其余合法源码，断言报错位置及 `.wait` 迁移提示。旧 parser、AGE、AAC 从各自正式入口检查相关旧写法。增加非 Future、缺接收者及不允许挂起上下文的定向对照，保原诊断语义。 |
| V-03 挂起时推进 | AC-02 | 复用 `tasks-actors.case.ad`、`plan1090_tasks_actors.rs` 和已具备真实调度观察的测试。未完成的 Future 让等待链输出 `before` 后挂起，另一条已就绪的链输出 `other`，随后发布值，原链输出 `after:42`。AV 同时断言一次等待挂起与一次唤醒。用依赖顺序或同步信号控制交错，不用墙钟睡眠猜测。旧 VM、AC、A2R 等按已支持的类型及挂起场景运行对应的行为检查，记录输出和终态。 |
| V-04 终态与所有权 | AC-02 | 运行现有立即就绪、延迟结果、错误、取消、关闭、迟到/重复回复、跨挂起 owned 值与有序清理用例。保原值、stderr、错误通道及资源账判据。 |
| V-05 生成与重解析 | AC-03 | 新旧文本通过正式增量入口验证 AST/CST 和诊断，确认新语法身份命中、旧身份隔离。生成/检验 AAC 语法数据，用实际 AAC 入口消费。验证 Auto 生成输出改用 `.wait`，原目标语言金样继续通过其原编译或执行检查。 |
| V-06 资产与用户入口 | AC-04 | 对活动源及文档进行分语言审计，逐条处置剩余命中。执行 async showcase 或同等仓内入口、教程代表片段，以及 `auto-ui` 025 的实际受检源入口及覆盖到的同源示例检查。需验证 UI 画面或交互时使用外仓既有后端测试入口。 |

- 旧版语言职责组从 `cargo t lexer parser infer ownership vm a2r a2r-compile a2r-actor-tests` 起，按 T-01 影响加入已含等待用例的转译、反向生成、HTTP 或集成组。
- ACE 语法与降级起点 `cargo t ace-source ace-syntax ace-semantics ace-lowering ace-aac-syntax ace-aac-bridge`，身份、增量或语义生产路径受改时补相应 owner 组。
- ACE 执行与消费者起点 `cargo t ace-av ace-native ace-a2x case-ace-m2-scheduler-968 case-av-language-parity case-ac-language-parity case-a2r-language-parity case-a2py-language-parity case-aac-gen1-language-parity`。各 lane 的既有 backend unsupported 和平台排除保原身份，并另外证明前门按本 Plan 识别新语法和拒绝旧语法。
- work 记录定向及职责组实跑结果。review 复核区分性反例与真实执行。merge 在冻结提交复核受影响并集和批量回归到期条件，记录测试发现、执行、排除数及各阶段实际用时。

## 7. 验收标准

- [ ] AC-01 · work。已支持的 Auto 源入口只能用 `.wait` 等待 Future，旧写法在源码阶段拒绝并指向新写法，普通 `wait` 名称与成员的现有合法用法通过。V-01、V-02。
- [ ] AC-02 · work。真实产物证明等待只挂起当前链，其他就绪链在它恢复前推进，结果回到原链。既有值、错误、取消、背压、所有权及清理判据通过。V-03、V-04。
- [ ] AC-03 · work。普通、调度、AGE、AAC 和 legacy 各入口与共享语法、语义和生成输出一致，实际支持的后端各由真实 consumer 验证。语法缓存及生成数据可重验。V-02、V-05。
- [ ] AC-04 · work。活动的规范、教程、示例、源模板、测试和已定位的 AutoUI 消费者完成迁移。仍出现旧拼写的条目可按历史、目标语言、迁移指导或有意负例解释。V-06。
- [ ] AC-05 · review/merge。独立核验四项验收与规范增量。冻结基面受影响并集通过，验证两仓落地身份并完成规范落地、归档和证据清理。

## 8. 执行步骤

实施树 `D:/autostack/.wt/lang-1299/auto-lang`（`plan-1299-dev`），受影响示例使用同组 `D:/autostack/.wt/lang-1299/auto-ui`（按该仓规则建立计划分支）。T-01 核两仓分支、提交、组内依赖解析及活动 Plan。证据目录为 `D:/autostack/plan-artifacts/plan-1299/`，开工时登记。计划状态和收据在语言仓主检出维护。

- [ ] T-01 · work · 无依赖。冻结 T-02 前的正反基线，按 profile/编译器/消费者归集活动拼写，核生成物及语法身份、普通 `wait` 名称冲突与活跃外仓消费，落实测试组和原支持矩阵。核 Plan 1007、1143、1277 的并行触面。能复现 V-01～V-06 的基线或具名缺口后交接。
- [ ] T-02 · work · 依赖 T-01。迁移 ACE 共享语法、CST 投影、源诊断、AAC 自举消费者与嵌入数据。核普通、调度、AGE 及需要同步的 oracle 入口。复用等待中间表示及后端路径，交 V-01、V-02、V-05。
- [ ] T-03 · work · 依赖 T-01。迁移旧 lexer、Parser 及场景入口，保留原 VM/转译行为。核实验自举前端的实际支持面、编辑器语法分类、源码生成和 Rust 转 Auto。交 V-01、V-02、V-05。
- [ ] T-04 · work · 依赖 T-02、T-03。迁移活动规范、示例、库、测试、夹具和受影响的 AutoUI 示例。固定 V-03 的可区分挂起证据，保留已有 case ID 和 oracle。运行 V-03、V-04、V-06。
- [ ] T-05 · work · 依赖 T-04。用当前提交形成覆盖矩阵并运行受影响固定职责组与必要集成检查，核对构建产物及宿主身份、原排除条件和残留拼写归属。
- [ ] T-06 · review · 依赖 T-05。独立复核 AC-01～AC-04、语法身份及双链运行证据，执行代表反例并补齐 Spec impact 元数据。
- [ ] T-07 · merge · 依赖 T-06。验证冻结受影响并集，按两仓依赖顺序落地、核真实提交和规范，归档 Plan；证据摘要入 Plan 后依仓库守卫清理 worktree 和暂存区。

## 9. 复审记录

- 2026-12-08 · `stage: new` · `PLAN-1299` r1 · `outcome: pass`（计划起草）· `next: work`（用户确认后从 T-01 开始）。语义基线为同日用户确认的 `.wait` 与调度要求，取材 `auto-lang@c5e7c1606e`、`auto-ui@188c1589`。第 4 节记录迁移前的 AV 比对，未实施验收。

## 10. 待澄清事项

待用户确认开工。T-01 负责核定冻结语料与当前消费者的归属。若发现需要修改语言仓和已定位的 AutoUI 示例以外的仓库，记录具体调用方、影响和必要改动，确认后进入相应实施。
