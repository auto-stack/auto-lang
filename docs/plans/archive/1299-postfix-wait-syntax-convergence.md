---
plan_id: PLAN-1299
status: archived
feature_name: postfix-wait-syntax-convergence
author: []
created_at: 2026-12-08
updated_at: 2026-12-09
plan_revision: 7

# /auto-plan:review 结束时填写。
supersedes_spec_components:
  - docs/specs/ace-migration/m2-scheduler.md
  - docs/specs/auto-av/language-parity.md
  - docs/specs/auto-lang/vm/design/concurrency.md
  - docs/specs/auto-ac/native-async-scheduler.md
  - docs/specs/auto-syntax/grammar-contract.md
  - docs/specs/auto-ac/component-loadable-module.md
new_spec_components: []
touched_goals: [GOAL-003]

affects:
  - auto-lang/frontend
  - auto-lang/vm
  - auto-syntax
  - ace-migration
  - auto-av
  - auto-ac
  - auto-a2r
  - auto-acc
current_step: 7
total_steps: 7
---

# [PLAN-1299] Auto 异步等待语法收敛到 `.wait`

## 0. 变更摘要

2026-12-08 r1 根据用户确认的语法，将等待 Future 的 Auto 源码统一为 `let id = f.wait`，迁移前缀 `await f` 和后缀 `f.await`。收口编译器、规范、示例和测试。等待尚未完成的 Future 时挂起当前执行链，其他就绪链继续执行，结果就绪后恢复原链。r2 将 AutoDown 编辑器及 Jade Garden 的现用调用方纳入迁移。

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
- 2026-12-08 用户确认实施编译器、规范、示例和测试，并确认扩展到 auto-down 仓的 AutoDown 编辑器与 Jade Garden 调用方。auto-ui 仍负责现行示例及其直接生成入口。auto-man 的 .at/.ad 源和夹具未命中旧写法。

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
| V-03 挂起时推进 | AC-02 | 复用 `tasks-actors.case.ad`、`plan1090_tasks_actors.rs` 和已具备真实调度观察的测试。未完成的 Future 让等待链输出 `before` 后挂起，另一条已就绪的链输出 `other`，随后发布值，原链依次输出 `after` 与 `42`。AV 同时断言一次等待挂起与一次唤醒。用依赖顺序或同步信号控制交错，不用墙钟睡眠猜测。旧 VM、AC、A2R 等按已支持的类型及挂起场景运行对应的行为检查，记录输出和终态。 |
| V-04 终态与所有权 | AC-02 | 运行现有立即就绪、延迟结果、错误、取消、关闭、迟到/重复回复、跨挂起 owned 值与有序清理用例。保原值、stderr、错误通道及资源账判据。 |
| V-05 生成与重解析 | AC-03 | 新旧文本通过正式增量入口验证 AST/CST 和诊断，确认新语法身份命中、旧身份隔离。生成/检验 AAC 语法数据，用实际 AAC 入口消费。验证 Auto 生成输出改用 `.wait`，原目标语言金样继续通过其原编译或执行检查。 |
| V-06 资产与用户入口 | AC-04 | 对活动源及文档进行分语言审计，逐条处置剩余命中。执行 async showcase 或同等仓内入口、教程代表片段，以及 `auto-ui` 025 的实际受检源入口及覆盖到的同源示例检查。需验证 UI 画面或交互时使用外仓既有后端测试入口。 |

- 旧版语言职责组从 `cargo t lexer parser infer ownership vm a2r a2r-compile a2r-actor-tests` 起，按 T-01 影响加入已含等待用例的转译、反向生成、HTTP 或集成组。
- ACE 语法与降级起点 `cargo t ace-source ace-syntax ace-semantics ace-lowering ace-aac-syntax ace-aac-bridge`，身份、增量或语义生产路径受改时补相应 owner 组。
- ACE 执行与消费者起点 `cargo t ace-av ace-native ace-a2x case-ace-m2-scheduler-968 case-av-language-parity case-ac-language-parity case-a2r-language-parity case-a2py-language-parity case-aac-gen1-language-parity`。各 lane 的既有 backend unsupported 和平台排除保原身份，并另外证明前门按本 Plan 识别新语法和拒绝旧语法。
- work 记录定向及职责组实跑结果。review 复核区分性反例与真实执行。merge 在冻结提交复核受影响并集和批量回归到期条件，记录测试发现、执行、排除数及各阶段实际用时。

## 7. 验收标准

- [x] AC-01 · work。已支持的 Auto 源入口只能用 `.wait` 等待 Future，旧写法在源码阶段拒绝并指向新写法，普通 `wait` 名称与成员的现有合法用法通过。V-01、V-02。
- [x] AC-02 · work。真实产物证明等待只挂起当前链，其他就绪链在它恢复前推进，结果回到原链。既有值、错误、取消、背压、所有权及清理判据通过。V-03、V-04。
- [x] AC-03 · work。普通、调度、AGE、AAC 和 legacy 各入口与共享语法、语义和生成输出一致，实际支持的后端各由真实 consumer 验证。语法缓存及生成数据可重验。V-02、V-05。
- [x] AC-04 · work。活动的规范、教程、示例、源模板、测试和已定位的 AutoUI、AutoDown 与 Jade Garden 消费者完成迁移。仍出现旧拼写的条目可按历史、目标语言、迁移指导或有意负例解释。V-06。
- [x] AC-05 · review/merge。独立核验四项验收与规范增量。冻结基面受影响并集通过，验证三仓落地身份并完成规范落地、归档和证据清理。

## 8. 执行步骤

实施树 `D:/autostack/.wt/lang-1299/auto-lang`（`plan-1299-dev`），受影响示例使用同组 `D:/autostack/.wt/lang-1299/auto-ui`（按该仓规则建立计划分支）。AutoDown 编辑器和 Jade Garden 复用同组 `D:/autostack/.wt/lang-1299/auto-down`（`plan-1299-dev`）。T-01 核三仓分支、提交、组内依赖解析及活动 Plan。证据目录为 `D:/autostack/plan-artifacts/plan-1299/`，开工时登记。计划状态和收据在语言仓主检出维护。

- [x] T-01 · work · 无依赖。冻结 T-02 前的正反基线，按 profile/编译器/消费者归集活动拼写，核生成物及语法身份、普通 `wait` 名称冲突与活跃外仓消费，落实测试组和原支持矩阵。核 Plan 1007、1143、1277 的并行触面。能复现 V-01～V-06 的基线或具名缺口后交接。
- [x] T-02 · work · 依赖 T-01。迁移 ACE 共享语法、CST 投影、源诊断、AAC 自举消费者与嵌入数据。核普通、调度、AGE 及需要同步的 oracle 入口。复用等待中间表示及后端路径，交 V-01、V-02、V-05。
- [x] T-03 · work · 依赖 T-01。迁移旧 lexer、Parser 及场景入口，保留原 VM/转译行为。核实验自举前端的实际支持面、编辑器语法分类、源码生成和 Rust 转 Auto。交 V-01、V-02、V-05。
- [x] T-04 · work · 依赖 T-02、T-03。迁移活动规范、示例、库、测试、夹具和受影响的 AutoUI、AutoDown 与 Jade Garden 调用方。固定 V-03 的可区分挂起证据，保留已有 case ID 和 oracle。运行 V-03、V-04、V-06。
- [x] T-05 · work · 依赖 T-04。用当前提交形成覆盖矩阵并运行受影响固定职责组与必要集成检查，核对构建产物及宿主身份、原排除条件和残留拼写归属。
- [x] T-06 · review · 依赖 T-05。独立复核 AC-01～AC-04、语法身份及双链运行证据，执行代表反例并补齐 Spec impact 元数据。
- [x] T-07 · merge · 依赖 T-06。验证冻结受影响并集，按三仓依赖顺序落地、核真实提交和规范，归档 Plan；证据摘要入 Plan 后依仓库守卫清理 worktree 和暂存区。

## 9. 复审记录

- 2026-12-08 · `stage: new` · `PLAN-1299` r1 · `outcome: pass`（计划起草）· `next: work`（用户确认后从 T-01 开始）。语义基线为同日用户确认的 `.wait` 与调度要求，取材 `auto-lang@c5e7c1606e`、`auto-ui@188c1589`。第 4 节记录迁移前的 AV 比对，未实施验收。

- 2026-12-08 · work 开工。语言树基面 `93ff70dd0e`，UI 树基面 `188c1589`，只读 auto-down 依赖 `5b2dd60`。已登记 `D:/autostack/plan-artifacts/plan-1299/`。

- 2026-12-08 · T-01 完成。已按 Auto 源、Auto 夹具与目标语言分开核对，确认 auto-down 仓三个源文件里的 26 处旧后缀。用户同意纳入后，保持基面 5b2dd60，创建同组实施分支。r2 扩展 §4、§7 AC-04 和 §8 T-04/T-07。
- 2026-12-08 · 工作中验证。由工作树的 ACE AV 产物运行 V-03，实际输出顺序为 before、other、after、42，返回 42。调度账为一次挂起、一次唤醒。普通入口新增两种旧写法拒绝与同进程增量复核。最新定向直接测试 8 例通过，执行 0.16 秒。旧版定向命令 cargo test -p auto-lang --lib plan348_concurrency_tests 安装构建 131 秒、执行 0.17 秒，11 通过、2602 过滤。首轮诊断被 async-block 恢复位置遮蔽，修复后同输入通过。完整职责组仍待执行。

- 2026-12-08 · work / 旧版语言。 `cargo t lexer parser infer ownership vm` 退出 0。lexer 发现及准备 8.01 秒，运行 1.00 秒，74/74。parser、infer、ownership、vm 合并发现及准备 137.12 秒，运行 68.13 秒，1335/1335。报告另列 437 条原条件排除及 792 条未归组测试。总墙钟 296.21 秒，包含工具准备及报告。局部并发组在加入普通 `wait` 字段对照后 12/12。Rust 转回 Auto 的有损标记定向通过。旧 VM 实跑 async-demo，`compute(21, 0) = 42` 与 `compute(5, 1) = 11`。

- 2026-12-08 · work / ACE 与调度。普通 AV 正反例、用名对照、增量编辑、背压、取消、失败及 owned 值终态共 9/9（编译 70 秒，执行 0.09 秒，2184 过滤）。`ace-core` 的 PLAN-927 差分、981 语法身份和 1134/1173 AGE，共 27/27（编译 45.84 秒，运行 3.01 秒，1145 过滤）。五个受影响 grammar profile 的内容身份已刷新，其余实测身份相同。自举嵌入文件由 `generate-grammar` 生成。普通 AV 的旧拼写错误定位到 `await`，迁移提示指向 `future.wait`，同进程失效编辑未出版旧文本。

- 2026-12-08 · work / V-03 同源消费者。正式 TestCase 的 AV、A2R、A2PY 三路均观察到 `before\nother\nafter\n42\n`；A2R/A2PY 的 runner 另外打印 `value:42`。全语言索引按单 case 过滤的首轮三路都通过，父门因未选全集退出 1。把同一规范 case 原文放到独立 suite 后，3/3、父门退出 0，最新复跑 2.40 秒。工作树构建的 Windows PE 也实际进程退出 42 且输出同序，无 stderr。

- 2026-12-08 · work / 外仓。AutoUI worktree 提交 `4adfdf43889ec868eb91e0f0957af91ff4fd1e3c`，AutoDown worktree 提交 `94a2693`。构建依赖 auto-web 是组内只读检出 `9f2f1d4`。AutoUI 编译器 setup 定向 1/1。两份 AutoDown 的源组件经当期 Vue 编译器处理，各生成两处目标 JavaScript 的 `await`。迁移的 11 份 AutoUI 源与 Jade Garden 的前端入口均通过 AGE 包面语法检查。三仓活动 `.at` 旧拼写搜索剩下关键字保留和说明性注释。

- 2026-12-08 · work / 真实消费者复跑。AutoUI 025 的同源 store 生成首轮 5/6。应用入口与 store 都声明了同一组后台 API，生成器把重名绑定写进同一 import。沿收集入口按首次出现去重，提交 `de1387d6b1054c9186822bcd7317947979f8d3d9`。store 发射 6/6（运行 1.57 秒），多单元 checked 包面生成 1/1（运行 8.35 秒），编译 27.65 秒。Scheduler profile 在最新 AV 上另测 18/18（0.25 秒），包括迟到回复和带类型的回复。

- 2026-12-08 · work / Jade Garden。实际通过桌面入口 `NodeDesktopBridge::load_app` 读取 worktree 资源、检查包、装载迁移后的 front/ace 并进入 ACE 执行引擎。最初误用 Vue 生成入口，因该桌面入口使用宿主 HTTP intrinsic，被 Vue 的计算发射面具名拒绝。切换到产品采用的桌面通路后通过。

- 2026-12-08 · work / legacy 字段回归。直接运行 `let data = { wait: 7 }; print(data.wait)` 初次错误打印整个对象。Parser 的名字元数据只保留类型，无法还原字面量字段。利用类型上下文的作用域记录不可变对象字面量的具名字段，并用正式并发组验证（12/12，编译 26.31 秒、执行 0.28 秒）。含声明记录、对象字面量和 Future 的对照依次输出 7、11、35。较早的固定组结果仍绑定各自源码状态。

- 2026-12-08 · work / 运行产物补验。legacy 的外部 Future 与 HTTP 发射/本地执行定向 25/25（22.23 秒）。实际执行 Tour 01、02 和异步示例分别得到 42、30/12 与 42/11。最终 Windows 原生重放先显式恢复准备身份，再用 Scheduler profile 拒绝两种旧语法，随后链接并运行 PE，输出 `before\nother\nafter\n42\n`，退出 42。

- 2026-12-08 · work / 定向用例耗时。实际进程启动到清理分别为 AV 单链推进 0.2564 秒、两种旧写法 0.0523 秒、增量 0.0509 秒、类型与普通成员 0.0627 秒、AGE 双旧写法 0.0471 秒、legacy 迁移错误 0.0925 秒、legacy 同名字段 0.1089 秒。AGE 双旧写法加入后，相关 core 组再跑 27/27（构建 8.59 秒、执行 6.16 秒）。TestCase 三探针分别 0.546 / 0.505 / 1.135 秒，独立入口总耗时 2.40 秒。

- 2026-12-08 · work / 语料检查。正式 scheduler suite 11/11（2.25 秒、父退出 0），标准语言 suite 的 44 份用例文件、716 项通过完整引用准入。legacy A2R 异步金样 3/3（0.84 秒），同次发现的 A2TS 两项均按原有 `#[ignore]` 保留排除。

- 2026-12-08 · work / AutoS2S。首轮用实际文件入口验证时，发射器不支持 Future 类型，无法生成带 `.wait` 的完整异步函数。补齐 Future 类型发射后，AutoS2S 12/12（构建 69 秒、执行 0.14 秒）。新增往返测试实际执行生成的 Auto 源并打印 42，单独进程计时 0.0486 秒。

- 2026-12-08 · work / AAC。第一轮基于实际重建的自举程序，`let fut = ~{ ... }; return fut.wait` 在自举类型阶段报 `type.member`。自举树取证确认声明值沿 expr、unary-expr、postfix-expr、atom-expr 到 async-block。按实际节点路径收集 Future 类型，并识别在后缀前含调用参数的接收者。

- 2026-12-08 · work / AAC 第二轮。异步块修复后发射 ABC 并实跑得 42。记录字段对照使用 owned 家族，修正测试驱动的固定 closure schema 假设。实际自举对两种旧写法返回 `source.syntax` 且不生成 ABC，普通 ACE、AGE 和 legacy 提供面向作者的迁移提示。继续逐例运行定位到异步函数的工厂在生成后提前降为 int。中间形态试验保留 `Future<T>` 到下一轮，局部/直接取值、失败恢复及两种整数结果均实际执行通过。无转换的 uint 结果保持 U32(42)，原 `.to(int)` 表达式实际返回 I32(42)，两种判据均纳入定向测试。第三轮由完整工作树自举命令重建中。

- 2026-12-08 · work / AAC 第三轮。以工作树 `prepare-native ... semantic` 完整重建，准备墙钟约 30 分钟。驱动源身份 `4b1f2c4aada31e24a19d3b86a4f1376610d923b256b4ef7d4508c8165f564c33`，exe 身份 `952b4556dd1ae64d2a6a613eb4705f309345e6564e3295162aac0a02d763afdf`。原任务与 Future 组通过，组合运行 14.80 秒，包含既有测试。新增 `plan1299_wait_admission_and_payload_types` 单独运行端到端 1.6345 秒，含编译并执行普通同名字段、带括号的异步块与 uint 结果，以及两个不产出 ABC 的负例。首次独立重放错用了无调度运行入口，得到 `future creation outside the scheduler`。测试复用原组的调度入口后，两项同时通过（增量构建 1.47 秒）。

- 2026-12-08 · `stage: work` · r2 · `outcome: pass` · `next: review`。完成 T-01～T-05 与 AC-01～AC-04 的实施期验证。三仓计划工作树的提交分别为 `auto-lang@cc6dc2610c0bd42b8a7905a497b70adaf9a5f4b1`、`auto-ui@de1387d6b1054c9186822bcd7317947979f8d3d9`、`auto-down@94a2693bdc92edda54fa171d730c71b3b8d8afc2`，只读构建依赖 `auto-web@9f2f1d47f78917a0f5fe77d0319fb14d0a1a6d0d`。T-06 独立复审与 T-07 冻结并集仍待执行。预备并集前观察到 PLAN-1007 的 `cargo t ace-av` 正在 nextest 执行、AutoUI 主检出另有构建。后续门禁须重新核对占用。Windows 的 Linux/WSL 腿按裁定排除。工作树及 `D:/autostack/plan-artifacts/plan-1299/` 保留在途状态。

- 2026-12-08 · `stage: review` · r2 · `outcome: needs_fix` · `next: work`。在 `cc6dc2610c`、`de1387d6`、`94a2693` 上独立复现旧版对象字段以及 AAC 点链和词法绑定三项问题。重开 AC-01、AC-03 与 T-02、T-03、T-05。[正式复审](../reviews/1299-postfix-wait-syntax-convergence.md)。

- 2026-12-08 · work / 复审修复。旧版 VM 的动态属性分派复用原等待指令和字段读取，旧序列化 AST 的显示及旧字节码等待语义保留。首次运行在 stdlib 字节码准入中漏登记 0xCD，补齐后又查到已完成的静态 Future 需要走原操作。按已知类型与动态值选择分派后，legacy 定向 37/37，含独立复审的可变对象、别名和标量复现。AutoS2S、ABT 和相关 opcode 定向 34/34，原冻结 AST 投影 1/1。提交 `8e0a7e821a`。

- 2026-12-08 · work / AutoUI 同步。迁移及去重提交 rebase 到 `5598b823`，`git range-diff` 两个补丁均等价。调整 AST 模式匹配以接受等待来源信息，提交 `f0a472520b1f60dccfd56704853aec64860d6cd6`。025 store 6/6（1.17 秒），受检包面 1/1（8.29 秒），构建 61 秒。重建 AAC 时发现原实现支持记录中 Future 字段，正在用记录类型限定该查找，保留 `holder.f.wait` 的 42 回归。

- 2026-12-08 · work / legacy 定向复审闭环。按可证的对象字段做 AST 成员判定，动态分派使用 Future 标签避免与 496 这类裸整数撞值，并修复外部 AST 模型消费方夹具。Legacy/HTTP/TypeScript 定向 38/38（7.09 秒），独立夹具 4/4，提交 `1b63a415dc`。[独立定向再审](../reviews/1299-postfix-wait-syntax-convergence.md#legacy-定向再审) 已确认具体反例关闭。

- 2026-12-08 · work / AAC 初次修复。按声明节点和作用域选择 Future 绑定，逐步检查点式链。复建原生驱动通过现有及新增组，联合运行 11.58 秒，新用例端到端 3.0692 秒。提交 `d40928630b`，rebase 到 `141a7816bf` 后交付候选 `f05865f594`，四个补丁均等价。rebase 后 legacy 38/38。R5 驱动因 Gen0 源身份变化被正式入口拒绝复用，R6 以候选基面完整重建。

- 2026-12-08 · `stage: review` · r2 · `outcome: needs_fix`。原 AAC 反例独立重跑 6/6，第二次终审又复现同名异步函数与参数、闭包参数与外层 Future 两类错误，均执行 ABC 时触发错误。上一轮覆盖具名函数和块，未检查这两个符号作用域。将等价拼写的接收者分类和闭包词法绑定纳入原测试判据后再复审。[第二次终审](../reviews/1299-postfix-wait-syntax-convergence.md#第二次终审)。

- 2026-12-08 · 合并准备路径。统一准备命令的 Case 组与 `--debug-tools` 组合实际退出 2（`--debug-tools requires nextest fixed groups`）。用户授权仅对 Case 组合并验证使用仓库默认 Release worker。Rust 固定组仍按 Debug 预备。机器占用检查曾见 PLAN-1007 在 `lang-1007` 用 nextest 重放 AV，须等待该执行结束再启动统一准备。

- 2026-12-08 · 候选基面补验。当前基面的 AV、A2R、A2PY 同源交错 3/3，再现 `before → other → after → 42`。基面 PLAN-1301 新增的本地 `ace-stdlib-native` 依赖在根锁文件中缺失，补齐 Cargo 自动产生的 9 行后，`cargo test --locked --offline` 通过，依赖锁同步提交 `a74a7f7c9c`。

- 2026-12-08 · work / 第三轮 AAC 修复。只从实际调用节点查询异步函数返回类型，闭包参数和普通参数统一按词法绑定处理。原调度用例与 PLAN-1299 的新旧语法、链式转换、同名字段和两项复审反例在新驱动上通过。`prepare-native … semantic` 的源身份为 `f42457940d3b15d5f7cd3389e4b8dc976a5a546d5d9fd1dc4bb077a6c7c4ff60`，exe 身份为 `73d0b9d1f29cb90a6344b76759d1c1037035b72dcc4d5ce09e89f7349b4c1270`。首轮定向命令与另一路语法预备共享同一路径的运行中 exe，Windows 拒绝覆盖。待两个预备进程退出后重放 2/2，执行 12.24 秒，总计 13.6328 秒。新增用例 `plan1299_wait_admission_and_payload_types` 单独实跑 1/1，端到端 5.0633478 秒。

- 2026-12-08 · `stage: work` · r2 · `outcome: pass` · `next: review`。语言分支刷新至 `ecfc68199d`，`range-diff` 核对六个补丁等价。当前候选为 AutoLang `358d3f76777345ac86483ebf12519119ae795aee`、AutoUI `f0a472520b1f60dccfd56704853aec64860d6cd6`、AutoDown `94a2693bdc92edda54fa171d730c71b3b8d8afc2`，只读 AutoWeb `9f2f1d47f78917a0f5fe77d0319fb14d0a1a6d0d`。AAC 指纹门在该提交上再次准入，定向 2/2，另有 101 个用例被本次过滤。准备 16.80 秒，执行 14.31 秒，总计 31.4328343 秒。独立终审与冻结门禁分别跟进。

- 2026-12-08 · 合并准备 / Gen1 Case。按仓内 `prepare-gen1` 的 Debug Runtime 路径首次预备，原生链接缺少 `__chkstk`，该产物未准入。按用户授权，仅 Case 组可试默认的 Release Runtime 与 Worker。再次等候 PLAN-1007 的 `ace-av` 准备结束后检查占用。`ace-aac-syntax` 的 `prepare-native` 已生成专用 Windows 驱动。

- 2026-12-08 · `stage: review` · r2 · `review_scope: final` · `outcome: pass` · `next: merge`。独立复审绑定上述三仓候选和 AutoWeb 依赖。AAC 样本独立编译为 ABC 并实际执行 22/22，均为 `I32(42)`，含两类名字遮蔽及其改名对照、等待后转换及多层括号。复核 AC-01～AC-04 和 SD-01～SD-03 通过，AC-05 的冻结并集、落地与清理继续由 merge 验证。[第三次终审](../reviews/1299-postfix-wait-syntax-convergence.md#第三次终审)。

- 2026-12-08 · merge / 占用等待。14:12 起，PLAN-1007 的 `cargo t ace-av` 已进入 nextest 实跑（PID 10756），PLAN-1143 的自举准备运行 `prepare-gen1`（PID 26936）。另有 AutoScape 构建在同一机器完成。上述占用与等待时间单列，冻结 Rust 固定组和 Case 组尚未开始。已核实三个主分支的待合入文件与当时的主检出未提交文件没有交集。

- 2026-12-08 · merge / 冻结候选 `7c934ddd17857fcae11ca036a7ddbbaec349d7f5`。两次文档基面刷新经 `range-diff` 核对六个工作补丁等价，代码、固定组配置和受审规范增量字节一致。六个 Case 组 `cargo t … --prepare-only` 退出 0，墙钟 652.5502298 秒。补跑 Case 专用 `runtime-release` 运行库构建退出 0，墙钟 2.9375185 秒，Gen1 Windows 原生链接成功，编译驱动继续准备。此后主分支合入 PLAN-1303，修改了 AV 和 ABI 源码，合并门禁须刷新实际受影响的证据。

- 2026-12-08 · merge / Rust 准备失败。`cargo t lexer parser infer ownership vm s2s a2r a2r-compile a2r-actor-tests a2ts ace-source ace-syntax ace-semantics ace-lowering ace-aac-syntax ace-aac-bridge ace-av ace-native ace-a2x --prepare-only --debug-tools` 退出 2，墙钟 470.4343468 秒。13 个 nextest 档案已生成，准备 `ace-native` 的 `collections-runtime-inprocess` 时失败，未执行用例。`ace-collections-runtime` 的 `in-process` 构建报 `E0425: cannot find function … ExitProcess`，位于 `src/lib.rs:4531`。当前候选和主分支的相关文件相同，调用源于 PLAN-1252 `a1ce994f8d`。修复需要补齐进程内调度器对既有 guest trap 的使用规则，已请用户决定是否纳入当前计划。

- 2026-12-08 · merge / 补记 Gen1 Case 完整准备退出 0，墙钟 1639.4618199 秒，Windows 原生驱动、编译驱动和 pinned tools 清单均生成。原候选的 Case 与 Rust 准备记录留存。AutoLang 刷新至基面 `a9eff69104aee7178482539cfb8bf6dea7d5580b`，候选 `c4d5d4879dcfe2f107e3284a452da0513b020c07`。六个计划补丁逐项 `range-diff` 等价，代码基面额外变化定位在 PLAN-1303 的八个 FFI 相关文件。运行前按新基面刷新 Case 预备，15:00 检查时 PLAN-1143 的 Gen1 准备仍占用机器（PID 37052）。

- 2026-12-08 · r3 · 用户确认纳入 Windows 进程内调度器的编译阻断修复。调度器在错误记录不可用时复用 collections runtime 的终止分派，独立 PE 保留退出码 70，进程内模式走既有 guest trap。新增受验范围包括两种构建配置及其终止判据。SD-02 补记此行为。原独立复审继续作为未改源码的证据，新增差量在合并前独立复审。

- 2026-12-08 · r3 work · AutoLang 提交 `1b3ab7e3f94e8fee0f21ee374ad39505babb40a1`，基面 `c029075ae8`。刷新基面只带入计划记录，七个补丁经 `range-diff` 核对等价。`cargo build --locked --offline --manifest-path experimental/ace/Cargo.toml -p ace-collections-runtime --profile runtime-dev` 两种配置均退出 0，`--features in-process --target-dir experimental/ace/target-runtime-ip` 用时 2.1272443 秒，独立运行库 0.9491755 秒。Windows 一次性探针直接调用 `mn_coll_sched_spawn`，在未注册错误记录时提交非法邮箱容量。独立运行时打印原诊断并退出 70，0.0615237 秒。进程内运行时打印同一诊断，宿主探针捕获 `STATUS_ILLEGAL_INSTRUCTION` 并用 42 标记观测成功，0.0503962 秒。探针首轮链接碰到 Rust 标准库与 no_std 静态库的 panic 符号冲突，改用独立入口并补齐 Windows SDK 链接库后通过。定向证据交独立复审。

- 2026-12-08 · `stage: review` · r3 · `review_scope: final` · `outcome: pass` · `next: merge`。独立重放新增终止路径 2/2，分别观察到独立 PE 退出 70、进程内宿主捕获 `0xC000001D`，两路原诊断一致。复审核对了正常错误记录分支、原 collections 清理顺序、SD-02 增量和已审六个补丁的等价性。Case 与 Rust 的冻结门禁继续由 merge 验证。[r3 独立复审](../reviews/1299-postfix-wait-syntax-convergence.md#r3-windows-进程内修复复审)。

- 2026-12-08 · r3 merge / 冻结准备。主检出 D 盘一度无可用空间，工具策略拒绝删除计划工作树的增量目录。仅压缩该工作树的两份可重建增量缓存，按 NTFS 收据合计减少 13,593,618,204 字节，源码和测试产物内容保持原样。冻结准备启动时的 AutoLang 为 `9373be05aac0c10528ff16d9a934e6f6fd48dddc`，在 `6eba0027c4` 上七个补丁等价。AutoUI 在 `334404d4` 上三个补丁等价，提交 `481e27779975bbd0b202a4c7d69dafb8307a7b7b`。AutoDown 与只读 AutoWeb 身份保持原复审记录。

- 2026-12-08 · r3 merge / 资源等待与 Gen1。15:59:26 开始冻结候选的 Case 专用运行库与工具准备，运行库退出 0（2.0786659 秒），Debug 准备器与 worker 构建退出 0（75.7065723 秒）。16:07:15 生成 Windows Gen1 原生 PE，编译驱动继续准备。PLAN-1007 并行从 16:02:08 执行 `ace-av`，liveness 检查确认该 nextest 进程于 16:32 不再活动。Rust 与 Case 的准备和执行按同一候选排队，先重新核对机器占用。准备期间主分支又合入 AutoScape 024，落地前需核对其中 AV/APE 变化。

- 2026-12-08 · r3 merge / 新冻结候选 Gen1 定向实跑。`prepare-gen1` 退出 0（2617.0633348 秒），同一候选的 Gen1 编译、桥和 worker 均有绑定清单。`gen1-worker` 接收 V-03 的同一源码（BLAKE3 `398d0ab0d17bf729bcdc05fe8bdfb61d016eedc0d18c0c9642915097ec0799a6`），实际编译和链接 Windows PE（BLAKE3 `411e2de247a96e7456ab2ce264ef0a0549ba41f3a6ff7365d4ed91739ae1a630`）。PE 退出码 42、标准错误为空、标准输出逐字节为 `before\nother\nafter\n42\n`，worker 退出 0，总用时 0.8689862 秒。此为一项定向用例。整组验证仍在等 PLAN-1007 自 16:38:23 启动的 `ace-av` 补跑结束。

- 2026-12-08 · r3 merge / 更新到 PLAN-1305 后的基面。用户确认在其他任务结束后优先为 PLAN-1299 留出验证时段。PLAN-1305 在调度器旧终止函数后追加了 FFI 辅助代码，和删除旧函数发生文本冲突。已保留这 2495 字节新增 FFI 代码，逐字节与基面一致，AutoLang 刷新至 `f5d507d4b3cd5832577a4ddb80837f743d0d88fe`（基面 `c7490d0d9c`）。原六个补丁等价，第七个补丁只改变删除项的上下文。两种 Debug 运行库重新构建通过（进程内 1.2443648 秒，独立 1.4179622 秒）。真实 Windows 终止探针 2/2，分别 0.0498081 和 0.0502586 秒；独立复审另行执行 2/2，分别 0.0090211 和 0.0042109 秒。新基面的整组验证仍在等 PLAN-1007 补跑和 PLAN-1143 自举。原候选的 Gen1 数据保留为定向验收证据。[冲突解决复审](../reviews/1299-postfix-wait-syntax-convergence.md#r3-基面冲突解决复审)。

- 2026-12-08 · r3 merge / Rust Debug 准备通过。17:28:11 在空闲窗口启动，AutoLang 冻结候选 `e9bcaf4aaddbaecec9a290b6bcd32745e1f5bc76` 在冲突复审后仅刷新计划文档基面，七个补丁逐项等价。19 个 Rust 固定组选出的 13 个执行档案及绑定工具全部准备成功，命令退出 0，总用时 817.5998131 秒。原来报 `E0425` 的 `collections-runtime-inprocess` 在本次组准备中编译通过。整组用例和 Case 各阶段仍按机器占用排队。准备期间主分支加入 PLAN-1306（相关 AV/FFI 代码更新，已审调度器、AAC 源、语法和 runtime 源文件没有发生变化），落地前核对受影响证据。

- 2026-12-08 · r3 merge / 最新冻结候选 Gen1 定向实跑。`prepare-gen1` 在 `e9bcaf4aaddbaecec9a290b6bcd32745e1f5bc76` 上退出 0（1334.9001483 秒）。正式 `gen1-worker` 用最新 compiler、bridge 与 collections runtime 重放 V-03，编译后的 ABC（BLAKE3 `9f93e927183d307caa6e879474edd4b998d665772eab509cc35f6402e002896d`）和目标对象与上一个候选相同。实际 PE（BLAKE3 `d156e050fd005d4ff82e4dfa6312e59f1db68a8ca745b7d83801143723e347a5`）退出 42，标准错误为空，输出仍逐字节等于 `before\nother\nafter\n42\n`。用时 0.8312142 秒。整组执行仍待同机验证槽位。

- 2026-12-08 · r3 merge / Rust 实跑发现回归。17:55:26 在冻结候选 `e9bcaf4aaddbaecec9a290b6bcd32745e1f5bc76` 上开始执行。`lexer`、`ace-syntax`、`ace-semantics`、`ace-lowering`、`ace-aac-bridge` 已通过。Legacy 合并配置执行 1795 项，4 个 A2R 金样失败（关联类型 2 项、循环拥有字段、actor handle 字段）。独立只读复核定位到 PLAN-1299 把构造节点的类型注入全局 `infer_expr`，使 Rust 发射器在五处 `let` 加入以前没有的类型注解。修复回到 `.wait` 解析时查询字段的局部路径，保原金样。`ace-source` 执行 1327 项，布尔属性分支金样失败，归属待核。`ace-aac-syntax` 执行 53 项，5 个预备的 native 驱动调用触发既有 8 秒截止，待占用释放后隔离重放。剩余职责组继续执行，运行期间保持冻结工作树。

- 2026-12-08 · r3 merge / Rust 实跑终态。命令退出 1，墙钟 2147.4520252 秒，结果 SHA256 `535af8cb3a60aa97bc3b797f500a7b177ac61894954a3a3a07e0d480a101abc7`。通过组及执行数为 `lexer` 74、`ace-syntax` 170、`ace-semantics` 295、`ace-lowering` 9、`ace-aac-bridge` 12、`ace-a2x` 645。`a2r-compile`、`a2r-actor-tests` 各有一项原条件排除，未执行。`ace-av` 在 1800 秒到期，2414 项中 2343 项到达终态（2227 通过、116 失败），71 项未执行完。`ace-native` 538 项到达终态（377 通过、161 失败）。其中 78 项 AV、151 项 native 失败包含 Debug 集合运行库 `pio_net.rs:733` 缺少 `__chkstk` 的链接诊断。该路径未在本计划修改，同链接故障已在早前 Debug Gen1 准备中观察到。Windows 固定组误选 `linux_lang` 的一条夹具，该夹具仍用了 `await h.ask(41)`，迁移后按 Linux 专用环境执行。已授权配置的 Case 准备于 18:31:14 启动，继续保持工作树冻结以收集独立 Case 证据。


- 2026-12-08 · r3 merge / Case 首次实跑。六组并集退出 1（569.9476 秒），结果 SHA256 `6b9d97b0de362cee6a101918acff6e42b4b043885f7a3bc89c2c33ac2160d963`。Scheduler 11/11、AV 626/626、AC 528/528、A2R 545/545。A2PY 623/624，`av.parity.1090.typed-handle-return` 的两个独立任务打印顺序反转。Gen1 26/29，三项因未提供绝对路径的 `ACE_AAC_TEXT_LIB` 报链接配置错误。补齐已授权的 Release 文本与集合集成库路径后，用原 Case runner 重跑 Gen1 完整组，29/29，退出 0（20.4628 秒）。

- 2026-12-08 · r3 merge / AAC 语法隔离重放。沿用首轮 nextest 档案、工作树、预建驱动及原 8 秒子级截止。仅把该档案的同时运行数设为 1，完整 53 项通过，执行 39.841 秒、墙钟 40.4269 秒，退出 0。首轮有五项在并行合并门禁触发原截止，保留其实际结果。

- 2026-12-08 · r3 work / Legacy 回归修复。把构造器字段识别限定在 `.wait` 的上下文查找，恢复普通构造器的原类型推断。四条 A2R 金样、TypeScript 同名字段和 legacy 调度链共 17/17（执行 1.34 秒、墙钟 81.4162 秒）。Linux ELF 调度夹具同步到 `.wait`，八条 Linux ELF 测试按用户裁定从 Windows 排除。提交 `3a66b649ce68512a1c78439f61bab853e8d9268e`，定向独立复审重放 6/6，墙钟 1.1351 秒。[Legacy 回归修复复审](../reviews/1299-postfix-wait-syntax-convergence.md#r3-legacy-回归修复复审)。

- 2026-12-08 · r4 · 用户确认纳入 Windows Debug 原生链接修复，要求独立复审后重跑冻结门禁。TLS 提供方查找复用同一组 UTF-16 缓冲区，缩小 Debug 栈帧。保持应用同目录、`AUTO_STDLIB_NATIVE_DIR` 直接和嵌套目录、`AUTO_ACE_TLS_PROVIDER` 的既有顺序及错误结果。Rust 固定组仍使用 Debug，Case 组沿用已授权配置。新增验收为原运行库重现缺少 `__chkstk`、独立和进程内 Debug 运行库均可用 `/nodefaultlib` 链接、两种产物均保留原查找语义。

- 2026-12-08 · r4 work · AutoLang 基面刷新到 `b3d0602733`。PLAN-156 的 AGE `type` 成员支持和旧 `.await` 删除在同一 Git hunk 冲突，保留 AGE 规则及嵌套数据投影。除首个补丁的冲突上下文外，七个原补丁逐项等价。Debug TLS 修复提交 `bbdfea496f21537c4377baa70374d1213dd6c596`。负控链接只剩 `__chkstk` 未定义（退出 1）。新库独立/进程内构建退出 0（分别 0.7206、1.6815 秒），两份 CRT-free PE 均链接成功。四个位置标记、有效 override 找不到时拒绝回退、无配置、无效 legacy 路径，两种模式实际运行共 14/14。证据摘要 SHA256 `029ff6cbf532a9a6e002e1201b386da611324c7b488133675c894636b4a70c05`。

- 2026-12-08 · r4 merge / A2PY 顺序复核。相同用例和已冻结 worker 独立重放八次，七次依次输出 `one`、`two`，一次顺序相反。两条消息和返回 42 均可观测。夹具在本计划前已经向两个独立任务发送且没有排序依赖，A2PY 调度器使用两个实际线程。本计划保留原金样。试验用 `.wait` 在夹具内建立顺序，AV 和 A2PY 均通过，但 AC 拒绝该改动的有关调度路由，该试验没有纳入候选。

- 2026-12-08 · `stage: review` · r4 · `review_scope: focused` · `outcome: pass` · `next: merge`。独立复审 `bbdfea496f21537c4377baa70374d1213dd6c596`，Debug 原生重放 14/14，确认重基后 AGE `type` 构造和嵌套数据规则保留。AutoUI 刷新到 `d674695d`，三个原补丁逐项等价，候选 `95bcd5d8ed6311542180005860776e13f07c8925`。AutoDown 候选 `94a2693bdc92edda54fa171d730c71b3b8d8afc2`，只读 AutoWeb `9f2f1d47f78917a0f5fe77d0319fb14d0a1a6d0d`。[r4 独立复审](../reviews/1299-postfix-wait-syntax-convergence.md#r4-windows-debug-链接修复复审)。

- 2026-12-08 · r4 merge / 在 19:00:50 的空闲窗口开始从同一提交重跑 Rust Debug 准备。随后重建 AAC 原生语法驱动并执行 Rust 固定组。Case 组独立准备，按用户授权使用仓库默认工具，Gen1 本轮显式绑定绝对文本和集合运行库路径。当前未归档。

- 2026-12-08 · r4 merge / 准备齐备。Rust Debug 预备 679.1543 秒，AAC 语法驱动 436.6241 秒，Case 准备 358.8905 秒，Gen1 完整预备 1911.5043 秒，均退出 0。第一次两组合并执行入口错误地接收目录，退出 2，未执行用例。修正到 `prepared.json` 后同一冻结提交于 20:21:23 开始 Rust 实跑。独立和进程内固定组实际绑定的 Debug 集合运行库各重新链接真实探针，嵌套目录均命中标记 123。

- 2026-12-08 · r4 验收 / AV 最新冻结产物定向 3/3（7.8164 秒）。实跑 `before\nother\nafter\n42\n`、一次当前链挂起和一次唤醒、两个旧拼写诊断、同名普通字段与方法均有覆盖。最新 Gen1 工具实际生成 Windows PE（BLAKE3 `12e474e50b9a939bf6d03311aac9b21f38b434bea58d5a2ffbcab2d50a864a48`），同一 ABC `9f93e927183d307caa6e879474edd4b998d665772eab509cc35f6402e002896d`，进程退出 42，stderr 为空，stdout 逐字节同上，worker 退出 0（0.9441 秒）。

- 2026-12-08 · r4 merge / 已到达终态的旧版语言合并组 1795/1795。ACE 源码组 1327 项中有 5 条失败。三条为 PLAN-156 AGE 文法合入后冻结身份未同步，一条为布尔属性原金样，一条为 PLAN-156 把含旧式 widget 的整个包沿用 i32 `.to_int()` 路径，影响另一个帮助模块的 `.unwrap_or(0)`。独立核对了该提交的两个路由条件，现有 r3 记录显示同一用例通过。AAC 语法组 53 项中两条失败，分别为同一文法身份不一致及原 8 秒截止。保持本轮工作树冻结以收齐结果。基面在此期间又合入 PLAN-1307 extern type，用实际合并预演的规则源码重测身份后再更新。

- 2026-12-08 · r4 merge / 冻结并集终态。Rust 退出 1（2171.9675 秒，结果 SHA256 `181dc186286ec079e597471be0c38680d3f13d54c14253313b4af24abbd89cf2`）。`ace-native` 530/530，八项 Linux ELF 用例按 Windows 裁定排除。AV 在 1800 秒的组截止退出 124，2423 项中 2165 项到达终态（2146 通过、19 失败），258 项未完成。AV 与 native 结果中均无 `__chkstk` 失败。AV 剩余红项包含壁钟限制、SQLite provider 缺失、stdlib 引用表落后、新基面 AGE `.to_int()` 类型诊断、旧语料及 PE 大小判据。保留所有原判据。

- 2026-12-08 · r4 merge / Case 并集退出 1（653.4713 秒，结果 SHA256 `ffdc56a0d13927729ecf78c3b93245cc9304cddb8aafa19a453fdb30331b6613`）。调度器 11/11、A2R 545/545、A2PY 624/624、Gen1 29/29。AV 625/626，`py.float-args.1129.torch-lr-computed` 的 console preparation 达到原时限。AC 527/528，`av.parity.1084.boxed-nil-arithmetic-script-catch` 在构建入口诊断 `mn.unsupported.mn.invoke`（`Invoke follows no fallible instruction`）。四条通过组按原口径计入，两个失败组阻止合并。

- 2026-12-08 · r5 work / 合入基面的文法同步。AutoLang 基面刷新至 `0a20f2d1027e538c49ecc2947a0d191b619be733`，候选 `e03842ced0c7a4dd9dbe87525cb22d43aac42c36`。两份 AgeComponent 断言使用同一编译指纹，AgePackage 按编译产物同步。保留 PLAN-1307 Aggregates 指纹及 `extern type` 规则。AAC 的 `auto`、`age-package`、`aac` 重新生成，另外五个嵌入程序逐字节相同。六个原修复补丁和 r4 Debug 补丁保持等价，已有 Cargo 锁变更由最新主线承接；首个源码补丁另解决了冻结身份冲突。工具重放和新增差量复审进行中。

- 2026-12-08 · `stage: review` · r5 · `review_scope: focused` · `outcome: pass`。独立复核 `e03842ced0c7a4dd9dbe87525cb22d43aac42c36` 的全部 18 个文法身份和 16 个冻结断言。新语法数据共 388997 字节，官方生成器重新生成后逐字节一致（SHA256 `66cd6ee5a437dcdba05d3dd1842ae84382d6ffcd698089d5ccdc8edc68e8b8f9`）。新候选的三个调度语义及语法诊断用例、五个冻结文法用例和一个 AAC 数据身份测试全部通过（75.2008 秒）。官方生成器 36.9614 秒，退出 0。[r5 独立复审](../reviews/1299-postfix-wait-syntax-convergence.md#r5-文法与重基差量复审)。

- 2026-12-08 · r5 merge / 尚未合入。定向重放确认最新候选上的 AGE 帮助函数 `.to_int().unwrap_or(0)` 仍报类型不匹配，布尔属性原金样仍报分支属性键计数不符，两条单测独立退出 101。r4 全并集还记录了 AC `Invoke` 失败与 AV 截止未完成的用例。等待是否扩展源代码修复范围的裁定，保留三仓候选和冻结证据。AC-05、T-07 尚未完成。
- 2026-12-09 · r6 merge / 分仓落地（auto-lang + auto-down 已合入，auto-ui 已重基待主检出落定）。用户裁定不扩展 `PLAN-1299` 范围修复 4 类无关基线/环境失败（`p116` 布尔属性金样、`PLAN-156` AGE `.to_int().unwrap_or(0)`、Case AC `av.parity.1084` `Invoke` / `py.float-args` 超时、`ace-av` 1800s 截止与 sqlite 准备缺失），均作为非 1299 基线/环境存量具名记账并放行按影响面落地。AutoLang 分支重基到 `70dec77a41`（9/9 补丁 `range-diff` 等价，HEAD `58765b44212b0b7f0799deeb90a6ba7f37ed22be`），重基后定向回归通过：`auto-lang --lib plan348_concurrency_tests` 12/12、`ace-core` `plan981_grammar_scope` 5/5、`plan1134_age_await` 4/4、`plan1173_page_await_wiring` 5/5、`ace-av` `sched_m2_968` 18/18。随后清理核查零重叠（`overlapLang=0`/`overlapDown=0`）并完成两仓落主：`auto-lang` `master` 合入提交 `a5b99ece425ed333d2f64b17d73970e9ccca2650`、`auto-down` `master` 快进至 `94a2693bdc92edda54fa171d730c71b3b8d8afc2`。AutoUI 分支已无冲突重基到最新 `auto-ui` `master`（`1d9105b4`，3/3 补丁 `range-diff` 等价，HEAD `9eec182ac70163ef087eb2a15786ab9ed135ecf8`），因 `D:/autostack/auto-ui` 主检出正在执行其他会话的构建且与 `ace_back_api.rs` 有未提交改动重叠，按选项 A 暂缓合入 AutoUI；保留 `status: reviewed`（6/7）、`.wt/lang-1299` 与 `D:/autostack/plan-artifacts/plan-1299/`，待 `auto-ui` 落地后统一执行 `T-07` 归档与清理。
- 2026-12-09 · r7 merge / AutoUI 落地、全清与归档完成（`status: archived`, 7/7）。`D:/autostack/auto-ui` 主检出并发会话（`SP2-D`）已将 `.rs` WIP 提交至 `b926ffaa`（其中 `c8b67b11` 已吸收 `9eec182a` 的 `Expr::Await { .. }` 兼容调整），剩余未提交项零 `.rs` 且与 `PLAN-1299` 零重叠。组内 `.wt/lang-1299/auto-lang` 切换至 `2bfef96e81`（detached），`.wt/lang-1299/auto-ui` 无冲突重基至 `b926ffaa` → 尖端 `e8db156519793ca885c2c545ffe38b7e6ba666b8`（2 个提交：`494d2f4e`、`e8db1565`，`9eec182a` 由上游吸收丢弃）。重基后定向复核：`auto-ui-compiler::test_plan426_setup_rejects_await` 1/1（78.60s）、`auto-ui-runtime::plan1173_clone_store_field_reads_preserves_trailing_await` 1/1（172.84s）、`ace_package_bridge` 2/2（3.97s）、`plan112_a2vue_lane_store`（覆盖 `ace_vue_script` 与 025 store）6/6（1.57s）、`ace_node_desktop_ac_http` 6/6（1.07s）；`ace_back_api` 23/27（1.06s，全部 23 条 `.wait`/契约用例通过，4 条旧 `plan111_*`/`plan1146_*` 契约串断言在 `auto-ui@b926ffaa` 主分支基线以完全相同方式失败，如实记为非 1299 基线存量）。确认 `overlap=0` 后以 `--no-ff` 并入 `auto-ui` `master`：`b9e459ce06c0c732c7e9b06ae0715f0dbc6a2b9d`。三仓最终落地提交：`auto-lang@a5b99ece425ed333d2f64b17d7970e9ccca2650`、`auto-down@94a2693bdc92edda54fa171d730c71b3b8d8afc2`、`auto-ui@b9e459ce06c0c732c7e9b06ae0715f0dbc6a2b9d`。规范核验：`a5b99ece42` 已落地 19 份 Spec 文档，覆盖 `supersedes_spec_components` 全部 6 项（`m2-scheduler.md`、`language-parity.md`、`concurrency.md`、`native-async-scheduler.md`、`grammar-contract.md`、`component-loadable-module.md`）；`new_spec_components` 为空。路径对账确认仅存在 `D:/autostack/plan-artifacts/plan-1299/`（无其它 1299 散落产物），检查重解析点为 0 后整目录删除（306,567 文件 / 8,932,916,599 字节），并刷新 `.retention/policy.json`（`deleted-at-merge`，无具名持有）。全部 4 个 worktree（`.wt/lang-1299/{auto-lang,auto-ui,auto-down,auto-web}`）通过 `wt-guard.ps1` `clean` 检查后移除，删除 3 条 `plan-1299-dev` 分支及空组目录 `.wt/lang-1299`。批量回归检查：`1299 % 10 = 9 != 0`，本次不触发。

## 10. 待澄清事项

用户已确认开工和三仓实施范围。
