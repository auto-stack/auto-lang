---
plan_id: PLAN-1097
status: archived
feature_name: ACE AutoUI 原生 AC 宿主和 W2 交付
author: [Codex]
created_at: 2026-11-19
updated_at: 2026-12-01
plan_revision: 61
current_step: 3
total_steps: 6
depends_on: [PLAN-980, PLAN-981, PLAN-978, PLAN-1071, PLAN-1078]
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md, docs/specs/auto-ac/native-backend-and-retirement.md, docs/specs/auto-ac/native-instance-state.md]
new_spec_components: [docs/specs/auto-ac/component-loadable-module.md, docs/specs/auto-ac/native-instance-state.md, docs/design/69-age-object-value-domain-and-recursive-records.md]
touched_goals: [GOAL-002]
affects: [ace, auto-ac, autoui]
---

# [PLAN-1097] ACE AutoUI 原生 AC 宿主和 W2 交付

## 0. 变更摘要

### 2026-12-01 r31 · AC-HOST B 层交接

[PLAN-1172](1172-ac-host-stateful-services.md) 承接 D-1097-13 的宿主态服务及 D-1097-11 的 AC 事件车道异步形态。先独立评审回调绑定、handler 挂起与恢复、取消、关窗后迟到结果和实例隔离，再交付 025 的 HTTP、code-editor 的行列读回及 W2 原页所需的 router/file 操作。1172 取已交的最小宿主和 T-03c A 层能力。1097 继续清其余页，T-03 消费 1172 的正式证据并逐页复验相应行。

### 2026-11-29 r14 · 原生模块实例状态进入 L2 设计

按本轮委托裁定，为 D-1097-01 单独立项，先评审 [Design 63 §8](../design/63-ac-autoui-native-host-seam.md#8-原生模块实例状态)，再定实施计划。状态根作首参、owned 状态和宿主错误返回一并设计，B1 先做原型对照现有模块副本模式。985 已签发 `UI-W1-AV`（35 个示例、70 个 Widgets 页），T-03 将 107 个构建探测输入逐项对回正式 W1 验收行。D-1097-03 的组件包导入和已能构建页的真窗验证可并行。当前为执行中 2/5，T-03 全量仍待状态能力等实际依赖。

**r14 本轮产出**：[Design 65](../design/65-ac-native-instance-state.md)（L2 草案 r2）——owned 状态与 B1
首参一并设计：状态根/入口帧/`acmod.state.*`/逐字段读回入口、`str` 的读写移出释放与借用规则、状态化
内部 ABI 的可返回错误出口（整个共享 trap 块，不只文本分支）、入口级事务与延迟释放队列、导入符号审计、
原型 P1–P6 与分批 B-1～B-5。字段形状普查已做成可复现脚本（`plan-artifacts/plan-1097/survey_field_types.{py,out}`）：
`str` 478 个；独立 record 字段只有 023-realworld（`User`/`Article`）与 041-auto-edit（`list`）。
独立评审 r1 `needs_revision`（1 阻断 + 5 应修 + 6 备注）、r2 `needs_revision`（11/12 关闭 + 10 条新 findings）、
r3 `needs_revision`（6 关闭 + 6 条细项），r4 **approve**（Design 65 §12 逐轮处置）。**L2 设计已批准**；
实施计划在评审通过后编号（本轮不取号）。`use` 包导入（D-1097-03）与已构建页的真窗验证不受阻，可并行。

### 2026-11-29 r13 · T-02 完成：原中文函数一腿补齐，`IF-1068-AC-DESKTOP` 签发

增量（两仓已落主：auto-lang `d8f2eec80`、auto-ui `9546befe`；独立复审第 5 轮 **pass**）：

- **无 `model` 的静态组件（D-1097-04 关闭）**：组件前门新增 AC 专用准入
  `compile_component_event_program_allow_stateless`——同一前门、同一唯一 verify，只放宽"至少一个 `model`
  字段"；strict 入口行为不变，AV 侧仍以 `component-shape` 拒它并走静态面（复审逐调用点核对：`_inner`
  只有两个包装调用者）。`acmod` 走放宽入口：init 返回 0、seed 无形参、文本叶仍是机器函数。
- **原中文函数**：`ace-hello-minimal` 的 `app-body.at`（`你好 Auto`）在真实窗口里由 AC 机器码求值
  （`LIT`／`FREE` 成对），证据 `engine=ac`、文本 `你好 Auto`、无状态 cell、`machine_dispatches=0`、
  `frames_rendered=9`、`errors=[]`，产物回执 `source_sha256` 与源文件一致。
- **OWNER 输入**：handler 至多三个 `i32` 标量载荷按回执 `params` 校形；无形参收载荷、个数不符、
  `Str` 载荷、非 `i32` 载体都在机器码之前具名拒；`machine_dispatches` 只计真实调用。
- **OWNER 权限**：撤权后事件不交付、`applies` 与机器派发数不动、状态不变；重新准入恢复。
- **init 帧**：`init` 只按 `() -> i32` 准入（`run_init` 永远零参调用）。
- 组：`cargo t ace-native` 348/325、`cargo t ace-av` 1965/1945——红项全部是已登记基线/环境
  （D-1129-06 ×22、D-1142-05 ×1、`foreign.prepared` 外部 C/Python 工具链 ×20 含 1148 新例）；
  合并后树上 `acmod` 16 例、宿主 12 例全过。
- **T-01 复跑**（静态准入后，107 页）：**8 页**构建出模块（新增 `ace-hello-minimal` 与 `widgets/{absolute,area-chart,bar-chart,donut-chart,line-chart}`），`component-shape` 一类清零；仍 99 页
  被拒，其中 **73 页**卡在 `str` 状态载体（D-1097-01）、15 页 `use`、5 页槽位、4 页结构、其余各 1。原始
  结果 `plan-artifacts/plan-1097/t01-probe2/results.tsv`。
- **收据签发**：`IF-1068-AC-DESKTOP` **已签**，边界具名：Windows x64；`state.mode: module`（每实例一份
  模块副本）；`Str` 载荷与 `str`/record 状态 cell 拒；标量载荷目前只有引擎级驱动面（窗口输入一律铸
  `Str`，尚无 `int` 载荷的产者）。V-AC-DESKTOP 与 V-AC-DESKTOP-OWNER 见 §5／§6。

### 2026-11-29 r12 · T-02 宿主侧交付：002 Node Counter 在真实窗口里由 AC 机器码执行

宿主侧（1161 范围）已实施、经四轮独立复审（终轮 pass）并阶段落主：auto-ui `cfc9b9ee`、
auto-lang `7a58e9f1b`；1161 已归档。要点：

- **文本叶出口关闭（Q-63-03）**：每个文本叶多导出一个 cranelift 生成的 thunk
  `acmod.text.<n>.v1`，帧 `(out: i64, cap: i32) -> i32`，拷出字节并释放 guest 的 `Str`；guest 取不到
  文本时返回 `i32::MIN + code`。`ac.mod/1` 未升版但 `thunk` 必填——首版编译器切片产出的回执需重建。
- **`BridgeEngine::Ac`**：`AUTO_UI_ENGINE=ac`／`load_ac` 把桥交给 AC 臂；窗口、会话、代际、UI 提交、
  证据面全复用，AV 臂代码未改。证据新增 `engine`／`module_sha256`／`machine_dispatches`。
- **V-AC-DESKTOP（002 一腿）**：真窗 `engine=ac`、3 次机器派发、帧 7–9、状态 `[[count 2],[count 1]]`、
  `applies=7`、`errors=[]`；运行时轨迹 `LIT`／`FREE` 各 10。套件 `ace_node_desktop_ac` 9/9；
  AV 控制面 5 例绿。
- **仍未交，故 T-02 不勾、`IF-1068-AC-DESKTOP` 不签**：① V-AC-DESKTOP 的"原 Hello／function 中文"一腿——
  无 `model` 的静态组件被组件前门拒（`component-shape`，D-1097-04）；② V-AC-DESKTOP-OWNER 的借用／owned
  输入与权限撤销未在 AC 臂单测。见 Q-1097-05。

### 2026-11-29 r11 · 复审 r4 pass 与编译器侧切片阶段合入

- **独立复审 r4**（对 `d1ca52ab0`）：**pass**。R-22／23／24 关闭；复审人自行枚举 `publish_pair` 的 10 条
  分支，除一条极罕见分支（R-27）外无"静默丢旧回执"。留 4 条**不阻断**的备注：
  R-25 分支 3 的错误文案不说旧回执路径且未测；R-26 "无旧对"时文案仍说"留在旧模块旁"；
  R-27 `exists()` 把元数据错误当作"不存在"（极罕见，可能静默丢旧回执）；R-28 规范 §3／§7 两句
  对应过强。**未修**——保持被复审的提交原样，记为后续项（随 1161 或下一切片处理）。
- **下游组** `cargo t ace-av`（`d1ca52ab0`）：1959 例，1943 过、16 红、33 跳过（80.0s）。16 红 =
  `c_provider_1125` ×8 + `py_lane_probe_1094` ×7（外部 C／Python 工具链的准备产物缺失，归档计划
  1152／1154 已记为 master 同形复现）+ `sys973_v03_process_spawn_capture_timeout_exit` ×1（并发负载
  超墙钟预算；本次隔离重放 2/2 绿，8.6s／8.4s）。
- **阶段合入**：master **`c96781599`**（`--no-ff` 合并 `plan-1097-dev` 的 5 个提交；与 master 无文件
  重叠、`merge-tree` 干净）。worktree 已快进到 `c96781599`，合并后的树上 `acmod` 两套 14 例复验全过。
  worktree **保留**（计划继续），plan-artifacts 目录保留。
- **Q-1097-03 关闭**：用户未就第四轮复审作答；按先前"接着 WIP 做，完成后走复审／合入"的裁定与计划
  合同（独立复审 pass 后阶段合入）执行。合入只在本地，未 push。
- **本切片交付边界**：`IF-1068-AC-DESKTOP` **未签发**——它要 V-AC-DESKTOP／OWNER 的真窗口与机器码
  事件证据，归 1161。T-02 仍未勾。

### 2026-11-29 r10 · 复审 r2／r3、两轮修复与三轮上限处的诊断

分支 `plan-1097-dev` 现有 5 个提交（base `d73215390`）：`433c79034` 首版 → `2ce8c8148`（r1 修复）→
`25e06b529`（r2 修复）→ `bfb08c21e`（r3 修复）→ `d1ca52ab0`（两条 lint）。**仍未合入 master**；
切片尚未取得独立复审 pass。

| 轮 | 对象 | 结论 | 新 findings | 状态 |
|---|---|---|---|---|
| r2 | `2ce8c8148` | needs_fix（2 应修 + 4 备注） | R-16 发布第二次改名失败会留下"新回执 + 旧模块"；R-17 规范声称的回执完整性超过代码；R-18 暂存目录按进程而非按调用；R-19 三处测试偏弱（比例阈值、丢弃结果、空过）；R-20 转发器检查两个盲区；R-21 引用的宿主文件不在本仓 | 前 15 条：13 关闭、2 以"已披露限制"部分关闭 |
| r3 | `25e06b529` | needs_fix（1 应修 + 2 备注） | R-22 发布还有两条失败分支会丢旧回执；R-23 同 stem 并发构建不串行；R-24 导出目录大小声明过小 | r2 的 6 条：5 关闭、R-16 部分关闭 |

复审人另做了 33 万轮确定性畸形镜像模糊（零 panic）与 12 类手工构造镜像，均已在新读取器上得到
具名拒绝或一致读出。

**三轮上限处的诊断**（技能规定：连续失败即先诊断再修）。为什么 r1、r2 的检查没抓到 R-22：
发布路径的失败分支在 Windows 上无法经公开接口确定性触发（要在两次改名之间把目录变只读），
而回滚被写成"尽力而为、忽略错误"的形式——没有可注入的故障点就没有 oracle，测试只能覆盖
"模块改名失败、其余成功"这一支。**设计／oracle 调整**：把发布的文件移动抽到
`acmod_publish::publish_pair`（`PublishFs` trait，真实实现 `RealFs`），新增测试目标
`tests/acmod_publish.rs` 用按**源路径**注入失败的内存文件系统逐分支驱动；并加进程级发布锁。
调整后第一跑就抓到测试自身的一处错（故障按目标名注入会同时命中"就位"与"放回"），证明 oracle
是活的。r3 的三条处置：R-22 已修并逐分支绑定；R-23 同进程串行化、跨进程不串行化写进规范；
R-24 以"导出目录大小必须装得下自身的头与表"拒绝。**这三条未经第四轮独立复审**。

**最终提交 `d1ca52ab0` 上的证据**：
- `cargo t ace-native`：运行器汇总 `346 tests run: 323 passed, 23 failed, 19 skipped`（36.4s；准备清单
  `9e6909d7551c3910` 与运行时源状态一致）；nextest JSON 349 started / 323 ok / 23 failed / 3 ignored。
  23 红 = 22 × 链接缺 `mn_pio_*`（**D-1129-06**）+ 1 × `GetEnvironmentVariableA` 审计（**D-1142-05**）。
  上一跑（`bfb08c21e`，r6）有 1 例 sched 报 `prep lock: 拒绝访问 (os error 5)`——并发环境抖动，本跑
  该例落回链接错；r8 那次同类抖动见 §0 r8 更正。
- 新增 **14 例**全 PASS：`acmod_loadable_module` 11 例（0.06–1.39s）+ `acmod_publish` 3 例
  （各约 0.07–0.11s，无需运行时库）。
- clippy：`cargo clippy -p ace-native --no-deps --lib --bins --tests -- -A clippy::eq_op` 退出 0，
  切片文件零诊断（不带 `-A` 被 D-1097-02 挡住）；rustfmt 对切片文件干净。
- 原始输出 `plan-artifacts/plan-1097/t-ace-native-r{4,5,6,7}/`、`clippy-r{2..5}.log`。

**待裁定**（见 §10 Q-1097-03／04）：① 是否对 `d1ca52ab0` 再做一轮独立复审（r4）后阶段合入——
按规程自动"复审—修复"循环已满三轮，本轮不再自动发起；② 下游消费者组 `ace-av`（V-1160-AV-CONTROL）
尚未跑，拟作为合入前的受影响并集执行；③ D-1097-01（72/107 页卡在 `str` 状态载体）是否立项。

### 2026-11-29 r9 · 编译器侧切片独立复审 r1（needs_fix）与修复

独立复审（子代理，`/auto-plan:review`）对 `433c79034` 给出 **needs_fix**，无阻断项，15 条
findings；修复提交 **`2ce8c8148`**（未合入 master）：

- **真实缺陷**（已修）：PE 读取器对镜像里的导出计数不做上界，伪造计数会直接尝试分配上百 GB
  并中止进程（R-01，复审人独立复现）；`symbol()` 返回不绑生命周期的裸指针（R-02）；并发构建
  共用暂存目录（R-07）；CLI 测试在未准备环境下会触发文本运行时的 release 构建（R-08）；无输入
  上限（R-09）；被自校验拒绝的产物仍留在磁盘、哈希读失败会写出空指纹回执（R-10）。
- **声明强于代码**（已修）：`symbol()` 实际不查回执（R-03）；负控 (g) 空过（R-04）；转发器导出、
  延迟加载导入未检查（R-05）；回执键"齐全"未校验（R-06）；`link_dll` 缺 `link_only` 的
  `cfg(windows)` 守卫（R-13）；支持库在模块不需要时被静默丢弃（R-15）。
- **修复中新引入并被自校验抓到的 bug**：转发器检查起初把 16 位的导出序号表按 32 位读。已修，
  并由 `acmod_forwarded_export_is_refused_with_a_matching_fingerprint` 绑定。
- **产品对齐**：`build-module` 原写死 `LegacyWidgetAlias::Reject`，而生产宿主（`ace_native`、
  `ace_package_lane`、A2R bridge、`ace_package_sfc`）一律 `Accept`。改为默认 `accept`，
  `--node-alias reject` 保留只认规范 `node` 的读法。
- **构建内自校验**：模块先链到私有暂存目录，回执按暂存字节生成并经装载器同一套规则核对，
  通过才发布（先回执后模块）；不通过不留产物。
- **测试**：7 例 → **10 例**，新增畸形 PE（伪造计数/段数/头偏移、空、零、噪声、镜像**每个前缀
  长度**、头部逐位翻转）、指纹吻合的转发器、回执完整性、输入上限、CLI 别名。
- **证据更正**：r8 所记"clippy 对新增代码无告警"未经证实——整包 clippy 被
  `native/src/workload.rs:128` 的 deny 级 `eq_op`（`d - d`）挡住，当时并未 lint 到 bin 与测试。
  以 `-A clippy::eq_op` 重跑后本切片文件零诊断（唯一落在 `link_driver.rs` 的一条在第 224 行的
  既有代码）。见 D-1097-02。

**固定组**（在提交 `2ce8c8148` 上，准备清单 `689a65645a7bce96` 与运行时源状态一致）：
`cargo t ace-native` 运行器汇总 `342 tests run: 319 passed, 23 failed, 19 skipped`（44.1s）；
nextest JSON 为 345 started / 319 ok / 23 failed / 3 ignored——两种计数口径之差（342 对 345、
19 skipped 对 3 ignored）未进一步归因，如实并记。新增 10 例全 PASS，单例 0.16–1.91s。23 红逐例
归类：22 例链接缺 `mn_pio_*`（**D-1129-06**）、1 例 `GetEnvironmentVariableA` 审计（**D-1142-05**）。

**T-01 逐页探测**（`ac-native build-module` 跑 W1 全量 107 页：39 个 `examples/ui` 源 + 68 个
Widgets 页；原始结果 `plan-artifacts/plan-1097/t01-probe/results.tsv`）：

| 页数 | 首个失败点 | 性质／责任 |
|---|---|---|
| **2 → 8** | 无（r9：`ui/ace-node-counter`、`widgets/kitchen-sink`；r13 静态准入后新增 `ui/ace-hello-minimal`、`widgets/{absolute,area-chart,bar-chart,donut-chart,line-chart}`） | 已通构建；`ace-node-counter` 与 `ace-hello-minimal` 已在真窗口里机器码执行，其余待接通 |
| **72 → 73** | `acmod.state.unsupported-carrier`：`str` 类型的 model 字段没有标量状态载体 | 单一根因。原生状态车道只收标量；Design 63 §6 划为"不做、另行立项"。见 D-1097-01 |
| 15 | `text source.unsupported`：`use` 不在本 source profile | 包导入接线（AV 走包车道的源准备）。见 D-1097-03 |
| 6 → **0** | ~~`text source.age.component-shape`~~ | r13 静态准入后全部构建通过（`ace-hello-minimal` 等），见上表 |
| 5 | `text source.age.slot`：声明槽位处期望 `node` | 前门语法，逐页看 |
| 12 → 18 | 结构/裸标签、`model` 字段、view-data 列表字面量、参数化 style 调用、重复 handler、绑定未定义 | 前门各自具名，逐页看 |

结论：W2 全量的大头是 **`Str` 状态 cell 进原生模块**（72/107），其次才是宿主接线；这两件都超出
本切片。

### 2026-11-29 r8 · T-02 编译器侧接缝交付（用户裁定：在 1097 内接着 WIP 做）

用户 2026-11-29 裁定上一会话遗留在 `plan-1097-dev` 树里的未提交 T-02 WIP 由本计划接着做，
[1160](archive/1160-ac-component-loadable-module.md)（编译器侧）的范围随之并入 1097 T-02 并归档；
[1161](archive/1161-ac-guest-host-dispatch.md)（宿主侧）保持独立，依赖改指 1097。本轮交付并提交
`433c79034`（**未合入 master**，待独立复审与阶段合入）：

- **更正 r6 的首错归因**：`expected fn, found node` 只是 `ac-native build-source` 的 source-profile
  路径不认组件源，**不是语言/前门缺口**。共享前门 `compile_component_event_program` 已受理 `node`：
  002 Node Counter 一次 lowering 得 6 函数 + 1 cell，全部经 `Program` 车道发射成功。
- **可加载模块**（`ac.mod/1`）：`acmod::build` → `link_dll`（`/DLL /NOENTRY /NOIMPLIB` + 显式
  `/EXPORT`）→ `<stem>.acmod.dll` + `.acmod.json` 回执（入口及机器帧、cell、源哈希、文本运行时身份）。
- **装载校验** `acmod_load`：按回执核对 ABI／模块 SHA-256／PE 导出集（缺、多都拒）／导入白名单，
  `LoadLibraryExW(DLL_LOAD_DIR|SYSTEM32)` 后逐符号解析；一律具名 `acmod.module.mismatch`
  （越界导入 `acmod.module.import`），在调用前拒。
- **产品入口** `ac-native build-module <file.at> [--output <dir>]`，成功前先自校验。
- **机器读回**：真调用 DLL 内 handler，轨迹 **0→1→0→0**；两份模块副本 `(1, 2)` 互不串。
- **Q-63-01 实测定案（本切片）**：采 `state.mode: module`（Design 63 的 B2）。同一路径只映射一份
  模块、共享状态（`acmod_same_path_maps_one_module_and_shares_state` 钉住）；实例隔离靠每实例一份
  模块文件。B1（状态根作首参）需闭包内全部函数改签名透传状态指针，超出"只接产品通道"范围，
  **未实现**，需要单文件多实例时另行立项。
- **固定组** `cargo t ace-native`：339 例，**316 过／23 红／19 跳过**（36.4s；工具准备 10m45s 首次）。
  新增 7 例全 PASS，单例 0.19–1.03s。23 红中 21 例为链接缺 `mn_pio_state_address` 等、1 例为
  1 例 `console_out_native_1041::out01_ac_windows_pe_import_closure_includes_console_api`
  （`GetEnvironmentVariableA` 审计，**D-1142-05**）；其余 22 例属 `sched_m2_1067`，其中
  `scheduler_owned_text_state_crosses_spawn` 该次报 `scheduler runtime: prep lock: 拒绝访问
  (os error 5)`，是并发环境抖动而非链接错（独立复审 R-1097-11 指出；r9 在提交上复跑时该例
  落回链接缺符号）。**该次组运行早于提交 `433c79034`，不能由产物绑定到提交**；r9 已在提交
  `2ce8c8148` 上重跑并绑定。对照：上回 332 例
  / 309 过 / 19 跳过 / 23 红，差值恰为本轮新增 7 例。本 diff 未触及调度器/平台 IO/文本运行时源码。
- **规范增量**（已在 worktree 备好，随合入沉淀）：新 `docs/specs/auto-ac/component-loadable-module.md`；
  `native-backend-and-retirement.md` 增"PLAN-1097：可加载模块通道"一节。

**仍未交**（T-02 保持未勾）：① 宿主侧派发面（1161）——真 Iced 窗口内由机器码 handler 接收 typed
事件、V-AC-DESKTOP/OWNER、`IF-1068-AC-DESKTOP` 签发；② 文本叶返回值出口未在机器侧调用验证
（Q-63-03）；③ 带 `msg` 载荷的 handler、多 cell、`f32/f64` 字段只有构建期覆盖；④ 本切片尚未经
独立复审与阶段合入。

### 2026-11-29 r7 · W1 外部条件解除（宿主阶段仍待 1160→1161）

985 r42（master `6fbdecaf7`/`d785ecf45`/`b1df7a8f5`）终账示例 **35/35**、Widgets 页 **70/70**，
正式签发 `UI-W1-AV`，D-985-W1-06 关闭。Q-1097-02 与 Design 63 的 Q-63-04 随之关闭：T-03 的
W1 分母前提已成立，**不再需要**局部 W2 探测的例外裁定。T-03/T-04/T-09 现仅剩一项前置——
T-02 交出的正式 `IF-1068-AC-DESKTOP`；T-02 仍等 [1160](archive/1160-ac-component-loadable-module.md)
→ [1161](archive/1161-ac-guest-host-dispatch.md) 合入（两计划 `drafting`，0/6）。本轮仅计划簿记，未改
产品代码、未跑固定组、未签收据。

### 2026-11-29 r6 · T-01 事实冻结与 T-02 首轮实测（宿主阶段仍阻塞）

T-01 冻结了源、宿主入口、AC CLI/产物与两侧 ABI，并对最小 Node Counter 跑了双向实测：
AV 控制面同源同预期全绿，AC 面五个 source profile 全部在**前门语法**处拒 `node`，且
`ace-native` 侧不存在组件 lowering 消费者与 host→guest 机器入口。原 r5 假设"宿主、ABI
可复用、只接机器函数"与实际代码层不符：宿主/窗口/事件/读回可复用（约 60%），缺的是
**一个 in-process、可承载 Str 与实例状态的 host→guest 机器派发面**，另加 AC 前门准入与
组件 MIR→native 编译路径。按 §5 "同一共用能力阻塞多页即提议专项立项"，本轮提出立项建议，
未改产品代码、未签任何收据。T-03 另受 985 `UI-W1-AV` 未签发阻塞（985 r41：35 示例已全有
AV 收据、70 个 Widgets 页已 69 页有页级收据，唯一未收为画廊首页 `index`，已收窄为 AGE view
文法的文本叶臂最小复现 D-985-W1-06 并由
[1162](archive/1162-age-view-text-leaf-attr-literal-body.md) 承接；签发仍待该页关闭）。详见 §5/§6/§10。

**用户 2026-11-29 裁定**：先出正式架构设计再拆专项。已入册
[Design 63](../design/63-ac-autoui-native-host-seam.md)，并拆出
[1160](archive/1160-ac-component-loadable-module.md)（编译器侧：可加载模块与状态根）与
[1161](archive/1161-ac-guest-host-dispatch.md)（宿主侧：AC guest 派发面）。1097 保留宿主切片验收与
`IF-1068-AC-DESKTOP` 签发职责，T-02 改为消费两份交据后取 V-AC-DESKTOP/OWNER。

### 2026-11-29 r5 · 最小 AC 宿主交付与逐页差额

先用已交 A/W1 子面完成 T-01/T-02，独立复审并阶段合入最小宿主，签发 `IF-1068-AC-DESKTOP`。该阶段可与 [1159](1159-w1-av-final-regressions-and-receipts.md) 的 W1 收尾并行。T-01 建逐页 AC 差额表，T-02 回填首批实跑并把直接 AC 语言缺口按批交给 [1144](1144-ace-ac-language-corpus-parity.md)。T-03 取得 [985](985-ace-m2-certification.md) 正式 `UI-W1-AV` 后完成全量验收，再签 `UI-W2-AC`。

### 原规划记录

2026-11-19。本计划独立交原生宿主与 W2。原 T-05/T-06 及对应 T-07/T-08 的 AGE 实施、验证、复审合入迁 [公共域](1102-age-ac-gallery-fusion-and-capabilities.md)、[G2](1104-age-ac-game-2d.md)、[G3](1105-age-ac-game-3d.md)。

### 2026-11-19 r3 · 接收AV-ONLY阶段与非AV检查恢复

用户已明确1078–1096只验AV，公共语料中AC/A2X等检查先以检查级#ignore暂缓。其未实现/未运行/失败不阻AV计划，不充PASS；本包进入对应后端开发/验证阶段后，逐check接手、移除本阶段标记并真实执行。共享源码、原oracle/条件/owner和本包完整验收门保持；不得要求AV计划先交非AVPASS。本轮仅修订规划。

### 2026-11-19 r2 · 公共语言语料按特性共源（仅规划）

按用户要求接[共享语料设计](../design/testing/ace-feature-organized-autodown-corpus.md)与1078的`IF-ACE-FEATURE-CORPUS/1`。AC所用公共语言切片复用language同Case、同source/project指纹，独立运行机器产物和诊断/资源检查。W2 完整源与 GUI/GPU/宿主负控保原门，实际 AV 子面已交可先行。 原任务ID/数量/进度与已有证据边界保持，本轮不施工、不迁实际测试。

拆分前，2026-11-19 从 [1068](1068-ace-m2b-three-backend-parity-and-aac-proof.md) 原 T-04 接过 AC 领域实现和独立交付。收据协议保留 `IF-1068-AC-DESKTOP`、`UI-W2-AC` 与 `IF-AGE-GFX-AC/<cap>`，各收据记录实际生产计划和版本。现为草案，所有验证待执行。


### 2026-11-30 r16 · 依赖交付收据：状态能力（PLAN-1165）落主，T-03 重基线

PLAN-1165（AC 原生实例状态，Design 65 的 B-1～B-5）已 merge 并归档：
auto-lang 合并提交 `7b2928130`、auto-ui 合并提交 `e35e5eaf`；规范
[docs/specs/auto-ac/native-instance-state.md](../../specs/auto-ac/native-instance-state.md)；Design 65 Q-65-01～06 全关。

**本计划获得的能力（可直接依赖）**：

| 能力 | 落点 | 证据 |
|---|---|---|
| 一份模块服务多实例（`ac.state/1` 状态根） | `acmod::build_root`、`acmod.state.{size,open,release}`、`acmod.call.<n>` | `acmod_state_probe` 2:1；`acmod_state_lane` 5 例（固定组） |
| `str` model 字段的原生状态（D-1097-01 的主阻塞） | str cell（16B owned 对）＋ epoch 延迟释放 | `acmod_str_probe`；lane `owned_str_cells_replace_once_and_release` |
| record model 字段（`User` 形） | record cell＋根释放覆盖 | lane `a_record_cell_round_trips_and_rolls_back`（含失败回滚与 canary） |
| 失败不结束宿主 | status 首位内部 ABI、trap→具名状态、导入审计拒 `ExitProcess` | lane `a_failing_entry_*`、`a_failing_init_*`；PE 导入表实读 |
| 宿主根模式 | `AcGuestEngine`（每实例一块根、`acmod.field` 读回、停止/释放） | `ace_node_desktop_ac` **15/15**（含 002 轨迹/两实例 2:1、001 str 读回、INITFAIL、600B/空串 str） |

**T-03 重基线（本收据的实测）**：把两条 W1 源根（`examples/ui` 的 `src/front/**/*.at` 与
widgets-gallery `pages/**/*.at`）逐文件经 `acmod::build_root` 构建（census runner 源码存
`plan-artifacts/plan-1097/acmod_census.rs`，输出 `census-1165.json`）：

- 扫描 208 个 `.at`（`src/front/**` 与 gallery `pages/**` 全量）：**81 构建成功**，127 失败
  （含 `types.at`/`components/*.at` 等非页面单元，以及 40 个页面入口文件）。失败分布：
  `use` **50**、`source.age.slot` 48、`source.age.structure` 11、`source.age.component-shape` 11、
  `mn.backend.lowering` 2、其余 5。
- **页面入口文件**（`app.at`/`index.at`，共 **40** 个）：**13 构建成功**，27 失败——
  `use` 15（D-1097-03）／`source.age.slot` 5／`source.age.structure` 3／`mn.backend.lowering` 2／
  `source.age.style-call` 1／component-undefined 1。
- **`acmod.state.unsupported-carrier`（`str` 状态载体）归零**：r14 的"107 输入中 73 个首卡在 str"不再是
  首错；`str` 页（001/002 等）现直接构建并可在宿主读回。
- 剩余清单按上列首错逐页回填（T-03/T-04）；`use` 归 D-1097-03。

**D-1097-01 状态更新**：`str`/record 状态载体已交付；该债务的"载体"部分关闭，剩余为各页下一层首错
（`use` 见 D-1097-03；slot/structure/lowering 见 T-03 逐页回填）。已在 KNOWN-DEBT 更新。


### 2026-11-30 r17 · T-03 回填第一批：状态化车道的数值载体

重基线后逐页定位首批可独立复现的 AC 语言缺口（T-03 职责内）：

- **003-converter** 首错 `mn.backend.lowering: slot 0 type 0 is outside the mn data/owned surface`：
  其 model 有 `double` 字段——状态化车道未把 `Stateful` 计入 `wide_carriers()`/`numeric_lane()`。
- 修复（1097 worktree 提交 `c146383ab`）：`LowerMode::Stateful` 纳入 `wide_carriers()` 与
  `numeric_lane()`，并把调用参数/结果的 wide 分支从 `mode == Typed` 改为 `mode.wide_carriers()`。
  新增门禁用例 `acmod_state_lane::a_double_cell_crosses_as_f64`（`double` cell 读写与 `+= 1.5` 数值运算）。
- 证据：`acmod_state_lane` **6/6 passed**；`cargo t ace-runtime` PASS（84）；`cargo t ace-native`
  355 executed / 23 红（与基线逐名相同）；页级 census **14/40 构建成功**（003 转绿）。
- 宿主冒烟（`AUTO_UI_ENGINE=ac`，003 原页）：装载成功、**0 错误**，`field_names =
  [celsius, fahrenheit, theme_name, dark_mode]`（帧仍因非交互桌面为空，D-1165-06 同因）。
- 剩余页级首错（27→26）按"是否 `use`"归类（逐文件核对源码）：
  - **包导入类（D-1097-03）共 24 页**：直接 `source.unsupported: use` 15 页（011/013/014/016/018/023/
    024/025/027…）；`source.age.slot: expected node` 5 页（027/029/031-image/031-paint/041，全部声明
    `use`）；`source.age.structure` 2 页（007-stats-board 2 条 `use`、026-database 2 条）；component-undefined
    1 页（012-clock，缺 `storage` 绑定＝包成员）。
  - **native HTTP 边界 1 页**：032-handler-async-probe（`http.client/1 calls are outside the native
    surface`），属 http/client 车道的 native 能力，另行归属。
  - **非组件页 fixture 2 个**：`remote-frame-e2e/fixtures` 与 `host` 源（`source.age.structure`），
    不是 W1 页面。
- 结论：**`use` 之后的所有剩余 W1 页面首错都归 D-1097-03 包导入接线**（24 页）；按 §5 的规则
  （同一共用能力阻塞多页、现有计划无实施归属）应就该接线取号立专项计划，1097 在其交付后逐页复验。
  003 转绿证明状态化车道对"标量+str+f64"页面已无语言侧阻碍。

## 1. 目标

以真实 Windows AC 机器码运行同源 AutoUI/Widgets，通过已有 Iced 宿主验窗口、输入、资源和生命周期，交 IF-1068-AC-DESKTOP 与 UI-W2-AC。

## 2. 架构方案

同一 Node 源经 Schema/Checked HIR、MIR、AC 机器函数和 967 typed Rust FFI 到达同一 Iced 宿主。宿主事件按版本路由到机器码 handler，状态和绑定由 AC 业务执行。原有 Rust 宿主、renderer、资源和入口可复用。共享语言、普通标准库和通用机器 lowering 的问题回对应 AAC、标准库或 ABI 生产任务修复。

## 3. 技术栈

复用 ACE native/Cranelift、967 typed ABI、978 候选 SDK、980/981 宿主与 AGE renderer、现有 TestCase/AutoDown 语料。实现时使用 `D:/autostack/.wt/lang-1097/auto-lang` 和需要的同组 `auto-ui` 工作树、分支 `plan-1097-dev`。证据归 `D:/autostack/plan-artifacts/plan-1097/`。

## 4. 需求分析与背景调查

985/A 已在 `95c7fbad8` 正式交 M2A-08。980/981 已有 HELLO/AXR0/SOURCE，原窗口与源接口可复用。完整 W2 取正式 W1 的全分母。归档 [1071](archive/1071-autoui-w1-av.md) 提供已交 U01、原分组与生产入口子面。其余 U02–U06 和关联 Widgets 取 [AutoUI 逐例交付表](../../../auto-ui/docs/plans/README.md#u04u06-逐例交付) 汇总实际 AV/Iced 阶段收据。U02 取 104，U03 取 105 正式汇总（含已交 124/125 的适用来源），U04–U06 按原 demo 和 Widget 页逐行接收各自正式 AV 收据。完整 W2 仍核完整 W1；A2Vue 走各自交付条件。宿主接缝最小切片可先取 A 的接口和正式同源用例。1067 已交的调度路径按实际用例消费，所需后续调度切片按 [AAC 归属表](../design/59-aac-native-bootstrap-and-compiler-subject.md#现有-ac-差额的实施归属) 接收。扩展 AGE 域另取 [1075](archive/1075-age-av-content-and-fusion.md) 对应同源 AV cap、原 981 类型及资源合同。进度以正式来源为准。

## 5. 详细设计

### AV-ONLY接收与本目标启用

1078的IF-ACE-FEATURE-CORPUS/1和1096的AV语言证书允许携带非AV#ignore/NOT_RUN行，接收时只核AV声明和迁移义务未丢，不以非AVpending回卡AV独立出口。本包实际验证自己的后端/代际时，由原生产任务逐check去掉AV阶段#ignore，保原平台/ignore与oracle，按当前同源/工具/SDK身份运行；失败属于本目标任务，必须修到本目标required齐才签其完整出口。1068/985的最终多端门及AAC独立门不接受忽略充PASS；AV阶段通过从不冒多端通过。

规范影响：公共作者/引用/选择/迁移协议由1078统一在拟`docs/specs/auto-test-case/feature-organized-corpus.md`沉淀；本消费者只在自身原SD/模块Spec记录实际Case引用、目标动作和正式证据，不再各写一套公共协议。AC-FC属于本包验收增量，原SD与目标义务全部保留。

### FC · canonical语言输入与旧义务承接

AC所用公共语言切片复用language同Case、同source/project指纹，独立运行机器产物和诊断/资源检查。W2 完整源与 GUI/GPU/宿主负控保原门，实际 AV 子面已交可先行。

由原T-01/T-02/T-03按其职责消费/迁移对应行，保原source/expected/check及条件，重复仅在完整输入闭包/语义等价时合并，原义务→canonical Case/check映射不得丢；既有固定组/suite/worker读者按1078接口切换，不新建按后端/代际维护的Auto副本。缺字段/目标接口由1078和实际producer在原框架有界补接，不要求本包先等全AV/全AAC完成。

| 交付 | 输入及边界 | 下游 |
|---|---|---|
| `IF-1068-AC-DESKTOP` | 980/981 已验接面、同版 ABI/SDK、同源最小中文函数与 002 Node Counter。T-02 取得 V-AC-DESKTOP 和 OWNER 实跑证据，经宿主切片独立复审及阶段合入后签发。**2026-11-29 r13 已签**：auto-lang `d8f2eec80`／auto-ui `9546befe`，边界见 §0 r13。 | W2、AGE 实际域、1068/985 |
| `UI-W2-AC` | 正式 W1 全 U01–U06、Widgets 加已验宿主切片，每行真机器业务、同窗操作、错误及资源。按阶段独立复审并合入，可在 W3 开工前交。 | 1074、OS064、1068/985 |

W2 独立签发。AGE 域由 [1102](1102-age-ac-gallery-fusion-and-capabilities.md)、[1104](1104-age-ac-game-2d.md)、[1105](1105-age-ac-game-3d.md) 消费正式宿主及 W2。宿主/W2 收据记录 source/Schema/compiler/ABI/SDK/机器产物/宿主 hash、oracle 和适用范围。

### 最小宿主的独立交付

T-01 从 M2A-08、980/981 正式接口和已交 W1 子面固定最小源码、CLI/SDK 入口、机器产物和 ABI。T-02 用原中文函数与 002 Node Counter 跑真实 Iced 窗口，核机器码处理器实际接收 typed 事件，业务状态与可见帧分别读回。按原 V-AC-DESKTOP/OWNER 验双实例、借用和 owned 输入、错误 ABI 或类型、关闭重开、迟到事件和最终释放。

两项验证齐后，沿原 review/merge 流程对宿主切片独立复审、合入并签发 `IF-1068-AC-DESKTOP`。收据固定源码、命令、ABI/SDK、机器产物与宿主版本、独立预期和负控。宿主阶段与 1159 并行，前者由 1097 交宿主，后者逐例向 985 交 W1 收据。985 签发 `UI-W1-AV` 后进入 T-03 全量验收。两阶段各自保留复审和合入证据。

### T-01 冻结的接缝事实（2026-11-29 实核）

| 接缝 | 冻结事实 | 证据 |
|---|---|---|
| 最小源 | `auto-ui/examples/ui/ace-node-counter/src/front/app.at`（sha256 `6016EB863F94499E…`，25 行：`node Counter`＋`msg Inc/Dec/Reset`＋`model var count int`＋`view`＋`on`）与 002 原计数业务同源 | 文件哈希；980 B-NATIVE-I 派生副本 |
| 宿主入口（已交 AV 线） | `ace_node_desktop_window.exe --source <app.at> --evidence <out.json> [--script] [--instances] [--min-frames]`；`AUTO_UI_ENGINE=ace` → `run_ace_node_desktop_app_entry_with_access`；窗口 `run_app_with_theme::<AceNodeDesktopWindow>` | auto-ui `run_vm.rs:65-94,188`；`auto-ui-runtime/src/lib.rs:117-157`；example 头注释 |
| AV 独立预期（控制面） | `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop p980_node_desktop_counter_trajectory_and_two_instance_ratio` → **ok**（轨迹 0→1→0→0、两实例 2:1 全绿） | 本次实跑 exit 0，0.18s（前置 `--prep-only` + `ACE_NODE_DESKTOP_PREPARED_RUSTC`） |
| AC CLI 与产物 | `ac-native build-source <file.at> --source-profile <core\|scalar\|text\|record\|text-record> --entry <name> --output <exe>`；产物 `<exe>` ＋ `<stem>.ac-link.txt`（含 backend/mir-lowering/units/manifest-fp/per-unit sha256）；五 profile 均为 `mn` 后端 `mn:msvc-x64/priv-i32-bool-v1+mir-v5` | `experimental/ace/target/debug/ac-native.exe`（2026-11-26 build，sha256 `96B03FD382A7632C…`）；`ac-native backend --json` |
| host→guest 机器入口 | **不存在**。`ace-native` 只出 COFF→PE exe，无 JIT/DLL；967 typed entry 仅载六标量、子 PE stdin/stdout 单发帧 `mn891.typed.frames/v1`，无可承载 `Str`／实例状态的常驻派发面 | `native/src/typed_entry.rs:1-15`；`link_driver.rs` 无共享库输出 |
| guest→host 效果面 | 已存在可复用：`Ui980Hooks`（`#[repr(C)]` extern "C" 表）＋`ui980.open/apply_text/apply_int/apply_bool/apply_str/poll_event/close` 符号；`WidgetHostProvider` trait | `ace_node_desktop.rs:141-244`；`av-core/src/widget_host.rs:155` |
| AC 对组件面 | `lower_checked_collections_age_component` 存在，但**仅** `ace-av` 消费；`crates/native`、`m2-build`、`aac` 零引用；`arm_of_domain` 无 component 分支 | grep 实测；`native/src/driver.rs:212-223`；`av/src/age_component.rs:355` |

**首轮判别结论**：可复用的窗口/renderer、`Component` 路由、会话·实例·代际纪律、guest→host 效果面、
负控与 frame/state 读回都在；缺的是三件编译器侧接缝——① 组件程序到 native 的产品通道
（**不是**语法准入：共享前门已受理 `node`，见 Design 63 §2），② 可加载模块与调用方状态根
（含常驻字段 cell 的寻址），③ 一个 in-process、可承载 `Str` 与实例状态的 host→guest 机器派发面。

### 逐页 AC 差额表（T-01/T-02）

T-01 在本计划材料目录建立下表，逐条导入已交 W1 的 U01–U06 示例和 Widgets 页。以原验收行、Case/check ID 为主键，引用原源码、预期、动作、资源/权限和平台条件。一页有多个原检查时分别登记。W1 收据逐批到达即追加，T-03 用正式 `UI-W1-AV` 核齐全量。

| W1 原例／检查 | 原源码与独立预期 | AC 入口与版本 | 首个失败点 | 修复责任 | AC 结果与复验 |
|---|---|---|---|---|---|
| U01 · 002 Node Counter 的原窗口与事件检查 | 980/1071 原入口与状态预期；0→1→0→0、两实例 2:1 | `ac-native`（2026-11-26 build，sha256 `96B03FD3…`），五 source profile 全测 | 诊断 ``text source.syntax: expected `fn`, found `node` ``，exit 1（五 profile 同错） | 组件程序到 native 的产品通道归 [1160](archive/1160-ac-component-loadable-module.md)；宿主侧归 [1161](archive/1161-ac-guest-host-dispatch.md) | 未通过。AV 控制面同源同预期 PASS（见上表） |
| 980 MIN-A-UI 最小副本 `ace-node-counter` | 同上独立预期，最小 Node 业务面 | 同上 | 同一源首错（前门拒 `node`） | 同上 | 未通过；前门准入后仍需 host→guest 机器入口 |
| W1 全量（35 示例＋70 Widgets 页中的已收行） | 逐页原 source/oracle/动作/资源条件，按 `m2-autoui.md` §14 登记 | — | 共用阻塞：前门准入＋组件 MIR→native＋host→guest 机器派发三缺一即全页不可跑 | 按 §5 提议专项立项；宿主切片仍由 1097 承担 | 未跑。待共用阻塞清除后按页探测并回填首个失败点 |


T-02 用已交原例实跑并回填。失败行记录失败阶段、诊断码或运行现象、可复现命令和工件身份。污染复验结果的环境或工具问题也按实登记。每行标明一个实施责任方；同一根因影响多页时，关联各原行。宿主、ABI/库或领域问题交对应现有计划；可独立复现的直接 AC 语言缺口按批交 1144，附原行 ID、最小同源复现、预期、实际结果和受影响页面。1144 交回修复版本及定向收据后，1097 用该版本复验原页并登记结果。

若首批实跑证实同一个共用能力阻塞多个页面，且现有计划均无实施归属，再凭跨页复现和影响范围提议专项立项。

| delta_id | 操作 | 目标 | 设计变化 | 验收 |
|---|---|---|---|---|
| SD-AC-DESKTOP | modify | m2-autoui.md 的实际支持条款 | Windows W2 与 typed guest/source/host 按真实交付登记 | AC-HOST、AC-W2 |

## 6. 测试设计

### V-FC-CONSUMER（work / 原T-01/T-02/T-03，未执行）

同一canonical source变化必须使本包实际目标/代际依赖失效并用独立oracle重验；单目标oracle变异、遗留旧活入口、删原义务映射、零选中/缺required检查和emit冒run分别判红。公共语言输入去重不减少旧资源/错误/恢复/平台条件；typed IR/后端专项及外仓完整产品保原owner。实际结果按Case＋check＋编译器/目标/动作＋source/SDK/provider身份记录，不以AV或其它代结果回填。

| 验证 | 真实输入与判据 |
|---|---|
| V-AC-DESKTOP | 980 项目入口，原 Hello/function 中文、002 Node Counter，主线程真窗口和机器码事件，分别验 CPU/可见文本、0→1→0→0、两实例 2:1。拆 UI submit、宿主偷读 AV、切断 AV/A2R guest dispatch 或 rustc guest 编译进行判别。Rust 预构建宿主合法。 |
| V-AC-DESKTOP-OWNER | borrowed/owned 输入、错类型或 ABI、权限、代际、关闭重开及旧代迟到，错误前拒、保旧、复原、最后 owner 释放；保源位置。 |
| V-AC-WAVE2 / NOCYCLE | 正式 W1 全组和原 oracle、同版 ABI，全 U 组和 Widgets 机器业务＋同一 Iced 窗口/交互/错误/生命周期；删必需组或改为 AV fallback 必红。完整 W2 且 W3 待交时可签 W2。 |

#### V-AC-DESKTOP-FEAS 首轮实跑（2026-11-29，未通过）

| 序 | 命令（工作目录） | 结果 |
|---|---|---|
| 1 | `./target/debug/ac-native.exe backend --json`（`experimental/ace`） | exit 0，五 profile 均 `mn` / `mn:msvc-x64/priv-i32-bool-v1+mir-v5` |
| 2 | `ac-native.exe build-source …/ace-node-counter/src/front/app.at --source-profile {core,scalar,text,record,text-record} --entry Counter --output …/plan-1097/probe-<p>.exe`（`experimental/ace`） | **五次全 exit 1**，诊断同为 ``text source.syntax: expected `fn`, found `node` ``；无产物 |
| 3 | `cargo run -p auto-ui-runtime --features ace-bridge --example ace_node_desktop_window -- --prep-only`（`auto-ui`） | exit 0，ui980 provider 就绪 |
| 4 | `cargo test -p auto-ui-runtime --features ace-bridge --test ace_node_desktop p980_node_desktop_counter_trajectory_and_two_instance_ratio -- --test-threads=1`（`auto-ui`，`ACE_NODE_DESKTOP_PREPARED_RUSTC=rustc 1.98.0 (88d9e12ae 2026-08-18)`） | **ok**，1 passed，0.18s——AV 控制面同源同预期全绿 |

判据：序 2 的拒绝码在**语法前门**而非组件语义，说明 AC 线尚未把 AutoUI 源纳入准入；
序 4 排除"源或宿主本身有问题"，把唯一差额定位在 AC 编译器侧三接缝与 host→guest 派发面。
本条不构成任何 PASS，也不替代 V-AC-DESKTOP／OWNER。


## 7. 验收标准

- [ ] **AC-FC｜owner_stage: work**：V-FC-CONSUMER及§5 FC逐原义务满足，公共语言唯一作者/本目标真实动作与独立结果/迁移映射均可追溯；原独立review复核，merge只接真实落主来源。未交required目标保pending，不因共享目录、少文件或另一端通过而降门。

| AC | 阶段 | 通过条件 |
|---|---|---|
| AC-HOST | work | V-AC-DESKTOP 和 OWNER 真执行通过。宿主切片经独立 review 和阶段合入后正式交 `IF-1068-AC-DESKTOP`。 |
| AC-W2 | work | 全 W1 源/行对应 AC 独立 oracle，正式 W2 释放 1074。 |
| AC-REVIEW | review | 独立核源、机器产物、宿主与运行证据、覆盖和负控。 |
| AC-LAND | merge | 已审变更与支持范围合入，保可定位收据、更新各下游交接。 |

## 8. 执行步骤

| task | owner_stage | depends_on | 工作及结果 |
|---|---|---|---|
| [x] T-01 来源与矩阵 | work | M2A-08、已交 A/W1 子面 | 钉最小宿主的源、入口、SDK、ABI 和独立预期。按 §5 建立逐页 AC 差额表，随 W1 收据补行。可与 1159 并行。**2026-11-29 部分完成**：源/宿主入口/AC CLI 与产物/两侧 ABI/AV 独立预期已冻结，逐页表已建并回填共用首错与三接缝；**未勾**——逐页行须待共用阻塞清除后按页探测才有真实首错。 **2026-11-29 r9**：模块通道打通后已对 W1 全量 107 页逐页探测并回填首个失败点（2 通／72 页卡在 `str` 状态载体／15 页 `use`／18 页前门语法，见 §0 r9 与 D-1097-01/03）；仍**未勾**——逐页的 AC 结果与复验要等状态车道与宿主侧。 **2026-11-29 r13 完成**：源/入口/SDK/两側 ABI/AV 独立预期于 r6 冻结；逐页 AC 差额表已按 107 页实跑回填首个失败点（r13 重跑后 8 页构建、73 页卡 `str` 状态载体、15 页 `use`、其余前门具名），原始结果在 `plan-artifacts/plan-1097/t01-probe{,-2}/results.tsv`。后续随 T-03 复验。"  |
| [x] T-02 机器 guest 与 typed 宿主 | work | T-01 的最小切片 | 跑通原中文函数和 002 Node Counter，取 V-AC-DESKTOP/OWNER 证据，经宿主切片独立 review 和阶段合入签发 `IF-1068-AC-DESKTOP`。回填首批逐页差额，将直接 AC 语言缺口按批交 1144 并追踪原页复验。**2026-11-29 阻塞**：AC 五 profile 全在前门拒 `node`（exit 1），且 `ace-native` 无组件 lowering 消费者、无 host→guest 机器派发面；V-AC-DESKTOP 的"真窗＋机器码事件"前提不成立，未取得任何收据证据。见 §10。 **2026-11-29 r8**：编译器侧接缝已交（`433c79034`，见 §0 r8）——Node Counter 可构建/装载/机器读回 `0→1→0→0`、两实例隔离；宿主侧派发面（1161）与独立复审/阶段合入未做，故不勾。 **2026-11-29 r12**：宿主侧已交并落主（auto-ui `cfc9b9ee`／auto-lang `7a58e9f1b`，复审四轮 pass）；002 Node Counter 真窗机器码执行成立。**仍不勾**：缺"原中文函数"一腿（D-1097-04）与 OWNER 两项 AC 臂单测，`IF-1068-AC-DESKTOP` 未签（Q-1097-05）。 **2026-11-29 r12/r13 已完成**：编译器侧（可加载模块、回执、装载校验、文本 thunk）与宿主侧（AC 臂、实例副本、派发、读回、证据）均已落主并经独立复审；002 Node Counter 与 Hello／`你好 Auto` 都在真实窗口里由机器码执行；OWNER 的帧/回执/载荷/权限/代际/关闭重开/迟到已验。`IF-1068-AC-DESKTOP` 已签（边界见 §0 r13）。 |
| [x] T-03 全 W2 | work | 正式 `IF-1068-AC-DESKTOP`、985 签发的 `UI-W1-AV` | 对账 W1 全量，逐项跑原组件、示例/Widgets 的机器路径与交互，核 V-AC-WAVE2/NOCYCLE 和每行复验结果。**2026-11-29 r7**：`UI-W1-AV` 已由 985 r42 签发（35/35 示例、70/70 页），此前置解除；仍阻塞于 `IF-1068-AC-DESKTOP`（待 T-02）。 **2026-11-30 r43**：`IF-1068-AC-DESKTOP` 已签；剩余包派生失败拆为 **T-03b**（见 §8；r64 基线 21 页待清 + 026/029 按 dyn 列表合同具名排除；P-01～P-04 与 r48/r50/r51/r59/r60/r64 已落地），本行继续收尾真窗帧与 1 页 `http.client/1` 具名边界。 **2026-12-01 r57 分母更正（合同事实，非新裁定）**：分母按 **104** 记账——`m2-autoui.md` §14 台账与 985 §0 r42 签发面均写「35 示例 ＋ 70 Widgets 页，025 具名移出」；census 的 107 是我的输入清单多收了 2 个 AC fixture（`ace-hello-minimal`/`ace-node-counter`）＋已裁定移出的 025。**现况：104 中通过 82、合同排除 2（treeview/filetree，D-1097-26）、仍失败 20。** **2026-12-01 r58 结项（用户裁定「全部转出、按现状结项」）**：剩余 20 页按 5 类能力面（`auto.*` B 层 ×6 → PLAN-1172；D-1097-11 future ×4；D-1097-27 store ×3；D-1097-24/25 dyn ×2；组件前门 ×5 → D-1097-28）自 AC W2 分母**转出**至各自后续计划；`native-instance-state.md` §8 已把这 5 类连同 D-1097-26 的递归记录边界一起载明为具名边界。**AC W2 收据分母据此为 104 = 82 通 ＋ 2 合同排除 ＋ 20 转出**。T-03 结项；转 T-04 独立复核。 **2026-12-01 r75 重基线（不勾）**：worktree 已合 master `0072d136d3`（PLAN-1170）；WAVE2 p30 **84/107**，与 p25 同一失败集合、无页转红。23 页分类：4 future（D-1097-11）、4 包单元 `widget` 声明、4 组件前门、3 B 层（PLAN-1172）、2 T-01b2（D-1097-15 缺口 2）、2 `mir.clone-type`（D-1097-16）、4 单页。T-03d 已把 `av.text.case/1` 接入状态车道（`48c7f5e4d3`，D-1097-22 关闭）；D-1097-21 由 1170 T-05 关闭。 |
| [ ] T-03b AC 包派生面 | work | T-03 页级 census | 承接 T-03 剩余的前门/包派生失败（r64 基线 21 页待清；用户 2026-11-30 裁定：作为本计划 phase，不另开计划；P-01～P-04 与 r48/r50/r51 的接线修复已落地）。P-01 页级单元闭包（`ui::ac_page_units`/`front_route_modules` 不再整包收 `front/pages/**`；入口页传递闭包，`routes{}` 多页 app 按显式路由集合）：修 4 个图表 widget 的 `app::alertdialog: unknown function toast` 串扰。P-02 兄弟部件模块（`use components.<mod>` 走 `append_widget_packages` 的 `LoadedPackage` 链，非普通 fn 单元）：018/027/038/041。P-03 裸 `[]` model 字段元素类型推断（初值字面量/使用；无法判定保持具名拒，不放宽为 `dyn`）：017/020/030。P-04 前导函数与具名边界（`print` 计次回执或具名边界、`toast` 宿主效果具名边界；其余 stdlib/future/move/routing/style-call/视图类逐页登记）。1 页 `http.client/1`（032）按原生面外具名排除，真窗帧仍归 T-03/T-04。 **2026-11-30 r49 接线面收口（不勾）**：可平权的装配缺口已补（P-01～P-04＋split/imports/promotion），剩 28 页全部归能力/车道面；页面未全绿，本行保持 open。 **2026-12-01 r75**：本行剩余 = `T-01b2` 列表元素桥（031-paint、028 当前首错；D-1097-15 缺口 2）＋ `mir.clone-type`（treeview/filetree；D-1097-16 构造层）共 4 页；其余 19 页已归 D-1097-11（4）、包单元 `widget` 声明（4）、组件前门（4）、PLAN-1172 B 层（3）、单页（4）。本行仍 open。 |
| [x] T-03c AC-HOST A 层 | work | T-03b（D-1097-13） | 模块内 JSON 值服务：`json.parse/stringify/has_key` 由集合运行时在模块内服务（Design 67 §4），与 AV 逐字节一致（`acmod_json_lane` 11/11），输出跨 4 KiB/1 MiB，`core` 浮点实链并通过装载导入审计。页级：028 越过 json 段（首错→D-1097-21），025 越过 json 段（→B 层 HTTP），031 不动；WAVE2 84/107 持平。**边界**：handler 的实际运行受 D-1097-17 约束（解析值的字符串数超过队列估计即在收尾 `-31`）。B 层另立计划。 |
| [x] T-04 W2 复核 | review | T-03 | 独立阶段复核 T-03 的全量结果。**2026-11-30 r49 挂起（用户裁定）**：剩余 28 页全部是能力/车道面（D-1097-08/09/10/11、D-1097-13 AC-HOST（含 025 的 json stringify）、verify 参数提升、view-escape、MIR clone-type 等；f32 文本显示与 1167 `list_remove` 已于 r64 回收），**不启动复核**；待这些面回收后连同真窗收据一起复核。 |
| [x] T-09 W2 合入与归档 | merge | T-04 | 落主并签发完整 `UI-W2-AC`，引用正式宿主收据，登记消费者版本并归档清理。**2026-11-30 r49 挂起（用户裁定）**：前置为 T-04 复核通过且能力面回收；当前 79/107 页级结果与代表页真窗不足以签 `UI-W2-AC`，不得提前合入/归档。 |

T-03 的 B 层依赖按实际受影响的 W2 行消费 [1172](1172-ac-host-stateful-services.md) 的正式版本和逐行收据。其余页面可先验证。原例通过并补齐真窗交互证据后进入 T-04，再由 T-09 签发 `UI-W2-AC`。

## 9. 复审记录

2026-12-01 stage: merge | plan_id: PLAN-1097 | plan_revision: r60 | scope: T-09 落主并签发 `UI-W2-AC` | outcome: **pass** | master: auto-lang **`36f19bdbe9`**（`--no-ff` 合并 `plan-1097-dev@078936487f`，14 文件 +4229/−1322；`mir_verify` 相邻 hunk 自动合并；master 既有 17 个脏文档未动）| receipt: **`UI-W2-AC` 已签**——Windows x64、`state.mode: root`；分母 **104 = 82 通 ＋ 2 合同排除 ＋ 20 转出**；证据面: census `wave2-p35-107` ＋ 真帧 68/71 ＋ 交互 11/11 ＋ 错误零非预期 ＋ 生命周期 3 页代表页 | 披露: D-1097-20 未修、041 W1 收据陈旧、`Str` 载荷拒为既有边界 | gate（**合并后 master 树实跑**）: `ace-syntax-grammar` **55/55**、`ace-core --lib` 129/2（既有）、`cargo t ace-native` **438/415/23**（红集＝基线：22 D-1129-06 ＋ 1 D-1142-05），**零新增红** | 消费者: PLAN-1074 已登记消费边界（追加，未动其既有脏改）| 复审: T-04 r59 pass | spec 增量: `native-instance-state.md` §8（递归记录边界 ＋ 20 页转出表）、`design/69`、frontmatter spec-impact 已填 | 985 签收: **待 985 按本边界确认**（1097 不代签）| 未 push | next: wt-guard 清理 worktree、归档。

2026-12-01 stage: merge | plan_id: PLAN-1097 | plan_revision: r61 | scope: T-09 补漏——auto-ui 合入 ＋ 清理归档 | outcome: **pass** | **补漏**: auto-ui 的 `plan-1097-dev@5c355db3`（r37 的 `adopt_engine` 越界 panic 修复）**此前从未合入 auto-ui master**——T-09 r60 只合了 auto-lang；本轮 `git branch -d` 拒删才发现。已 `--no-ff` 合入 auto-ui master **`3db70f9d`**（1 文件 +13）。 | gate（合并后 auto-ui master 实跑）: `ace_node_desktop_ac` **20/20**（单线程；首次 19 红是 master 冷 target 的 `prepared Rust provider missing`，`--prep-only` ＋ 用 prepared 清单的 lib 路径后转绿）| worktree 清理: wt-guard 四树全 clean → 移除 `auto-lang`/`auto-ui`/`auto-down`/`auto-web`，删两仓 `plan-1097-dev` 分支，`rmdir D:/autostack/.wt/lang-1097`；四仓 `worktree list` 均无 lang-1097 残留。**修了两处 WSL 坏指针**：`.git/worktrees/auto-lang20/gitdir` 与 `down14/gitdir`（`/mnt/d/...` → `D:/...`），以及 `auto-down/.git` 文件——否则 `worktree remove` 报 prunable/validation failed | spec 增量: 无新增（沿用 r60）| 未 push | next: 归档。

**归档附注（2026-12-01）**：① `UI-W2-AC` 已签、两仓落主、四 worktree 清理、跨链接已改。② **一处提交归属偏差须披露**：`ee4f870790`（登记 1074 消费边界）用 `git add <file>` 提交了整个 `1074-autoui-w3-a2r.md`，**连带提交了该文件会话开始时就存在的用户未提交改动**（r6 记录：1168 收据前提、AC-03 措辞、`plan_revision` 5→6）。内容完整保留、未丢失；仅提交信息未提及这部分。未重写历史。③ 985 签收仍待其确认，本计划以 1097 侧 `UI-W2-AC` 已签、T-04 pass 归档。

2026-12-01 stage: review | plan_id: PLAN-1097 | plan_revision: r59 | round: 1（T-04，对象 `plan-1097-dev` 相对 master 基） | outcome: **pass**（附 1 条具名未关闭） | 四步: ①清单审计 25 例判别性用例全绿（state_lane 8／package_lane 8／t05_text 5／ace-core list_generic 1／grammar p1097 3），每条收据对得上测试或 §8 | ②扫描: 无 dbg/println/TODO/FIXME/HACK/todo!，两处 eprintln 在测试文件，无 #[ignore]，auto-ui 干净；**具名未关闭 D-1097-20**（回滚隐藏 cell，r74 发现，未修）| ③健康: 触碰的 6 文件 rustfmt 干净（3 个是本计划弄脏、`078936487f` 修掉）；`lower.rs:1311` 等 diff 在 master 同样存在，非本计划引入 | ④spec-impact: frontmatter 已填 | 门禁（`078936487f`）: grammar 55/55、ace-core 129/2、ace-native 438/415/23（均基线）| 结论: **T-04 pass**；W2 边界 = 82 通 ＋ 2 排除 ＋ 20 转出，附 D-1097-20 与 041 陈旧收据两条披露 | next: T-09
2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r58 | scope: T-03 结项（用户裁定「全部转出、按现状结项」） | outcome: **pass** | 无产品代码改动 | §8 新增「其余 20 页按能力面转出」表（5 类／页面／首错／去向）| 债务: D-1097-11/23/24/25/27 加转出注记，新建 D-1097-28 | T-03 标 `[x]`；分母 = 104 = 82 ＋ 2 ＋ 20 | next: T-04

2026-12-01 stage: goal | plan_id: PLAN-1097 | plan_revision: r57 | scope: 分母更正为合同事实 + 20 页归属裁定表 | outcome: blocked（归属待裁） | 无产品代码改动 | **分母 104 = 合同事实非裁定**: `m2-autoui.md` §14 与 985 §0 r42 均写 35+70、025 移出；census 107 多收 2 AC fixture + 025 → 已记入 T-03 任务行 | 现况: **104 中通过 82、排除 2（treeview/filetree）、仍失败 20** | 20 页归属（裁定就绪表）: `auto.*` B 层 ×6（含 041）→ PLAN-1172；D-1097-11 future ×4 → 需新计划；D-1097-27 store ×3（含 018）→ 需新计划；D-1097-24/25 dyn ×2 → 需新计划；视图/未来值 ×5 → 需新计划 | 三种裁定: ①全部转出按现状结项（需先扩写 §8）②部分进 W2 ③全部进 W2 | 本轮 `AskUserQuestion` 未获答复 | 未做: 归属裁定、§8 扩写、T-04/T-09 | **`UI-W2-AC` 未签发**。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r56 | scope: GAP-A/GAP-B 文法修复 | outcome: **pass**（产品修复，**非** T-04） | auto-lang `083f8d661d` | 用户裁定「立项修文法」| GAP-A: `age-model-field` +第三备选 `var? name = <pratt>`（排在列表臂后）| GAP-B: `object-key` +11 核心关键字备选 | 判别力: `plan979_age_grammar.rs` +3 例，双向负控（撤 A→2红1绿；撤 B→1红2绿）| 门禁: `ace-syntax-grammar` **55/55**、`ace-core --lib` 129/2、`ace-native` **438/415/23**——**跨 profile 零回归** | 页级 p35: **84/107 持平、零回归、零转绿**；018/041 越过语法门 → 018 转 D-1097-27（store 裸 `[]`）、041 转 B 层（dock-layout `use auto.json`）| 附带核实: AV `--project` 不带修复也能装载 018 → 修复是让 AC 与 AV 一致，非新准入 | 未交: 018 待 D-1097-27、041/020/030 待 B 层；T-04/T-09 | **`UI-W2-AC` 未签发**（82/104）
2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r55 | scope: D-1097-26 排除 | outcome: **pass**（合同变更，**非** T-04） | auto-lang `822d2a6921` | 用户裁定「扩写 §8 后排除」| `native-instance-state.md` §8 +「经容器自引用的递归记录仍无 Dyn 承载」（形状/根因/影响面/排除性质）| D-1097-26 关闭（treeview/filetree 转 AC W2 合同具名排除，不计 PASS，与 D-1097-14 同族）| 三路线留 Design 69 | 未交: 其余 20 页归属；T-04/T-09 | **`UI-W2-AC` 未签发**（82/104）

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r54 | scope: 041 定位 + 两缺口影响面 | outcome: **pass**（诊断，**非** T-04） | 无产品代码改动 | 方法更正: r53 逐块隔离有缺陷（各块单测各有语义失败），改用「前缀+累加真实块」→ `+on` 触发语法错 → 逐臂 `.ActConsole` → 逐语句第 318 行 | **041 根因 GAP-B**: 对象字面量键是软关键字 （`{type:…}`/`{fn:…}`/`{if:…}`/`{let:…}` 全崩，`{kind:…}`/`{id:…}` 正常，非首位也崩）| **018 缺口精化 GAP-A**: `age-model-field`（`auto-source.at:1212`）只收「带类型注解」或「= […]」，无类型非列表初值（`= null`/`= 0`/`= "s"`/`= true`/`= {…}`）**全部失败** | **影响面**: GAP-A 仅 018 的 2 文件、GAP-B 仅 041 + dock-layout 包 2 文件 → **合计只影响 2 页，各自封闭** | **最终更正**: D-1097-23 四页=三种独立根因（018 GAP-A／041 GAP-B／020+030 `auto.*` B 层），「多组件派生」定性对 4 页**都不成立**，债务条目已重写 | 代价: 两处都在跨 profile 共享文法，须全量 grammar 回归；GAP-A 还需投影决策（`= null` 的声明类型）| 未做: 两处文法修复、T-04/T-09 | **`UI-W2-AC` 未签发**（合同分母 82/104）。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r53 | scope: D-1097-23 矛盾定位 | outcome: **pass**（诊断，**非** T-04） | 无产品代码改动 | 探针 `widget_unit_probe.rs`（包车道同一入口 `project_age_package_unit`）逐层二分: 最小 `widget` 体 OK、+use OK、+前导 fn OK、真实文件前 21 行 OK、**`var book = null` → ERR `expected fn, found widget`**、`var chapters = []` OK、全文 ERR | **结论（确凿）**: 018 失败是 **model 字段裸 null 初值**让 widget 块备选匹配失败后整块回退，**与多组件派生无关**；报错文案严重误导 | **推翻**: r51「22 页无一能靠接线修复转绿」对 **018 不成立** | 未做: 修裸 null 初值（文法/投影缺陷，需评估影响面）、020/030/041 是否同因（**未验证**）、T-04/T-09 | **`UI-W2-AC` 未签发**（合同分母 82/104）。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r51（对 018 的断言已被 r53 推翻） | scope: 再归因 027 | outcome: **blocked**（22 页无可接线修复项） | 无产品代码改动 | 027-file-manager 首错 `module components::native_directory: unknown module auto`；实查该文件开头是 `use auto.fs/file/image/path`——**`auto.*` 是后端会话命名空间**（`back_provision`/`append_contract` 提供），文件自述 "Legacy VM directory access. The checked lanes use their `file:list` session binding." | 归口: **B 层宿主态服务（PLAN-1172）**，与 025 `http.client/1`、032 `Http.get_json` 同族；**非接线缺口，本计划内不可修** | 印证: 027 的 W1 收据走 `--project` 已收 → W1 与 AC 的差距正是后端服务面 | **本轮结论**: 我逐一找"接线缺口就能转绿"的页面，**22 页里没有**——前六轮结论一致: 剩余页面无一能靠本计划内接线修复转绿 | 未做: T-04/T-09、各能力面立项（待裁定） | **`UI-W2-AC` 未签发**（合同分母 82/104）。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r50 | scope: 生命周期证据打通 | outcome: **pass**（实证，**非** T-04） | 无产品代码改动 | 实测 3 页（012-clock／ace-node-counter／widgets/alertdialog）结果一致: `engine=ac`、`machine_dispatches=1`、**会话 gen1 `closed=true late_dropped=1`；重开得 gen2 `closed=false`** | 这三条正是 `V-AC-WAVE2` 要的生命周期 | T-03 证据面: 页级 82/104、真窗 68/71、交互 11/11、错误零非预期、生命周期代表页通道成立 | **`UI-W2-AC` 未签发**。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r49 | scope: 错误证据统计 | outcome: **pass**（实证，**非** T-04） | 无产品代码改动 | 全量统计 68 个 `engine=ac` 证据: `errors` 全为"无绑定" **67** 页（我的探测行为，非产品错误）、仅 `Str` 载荷拒 **1** 页（已签收据边界）、**其它错误 0** | 11 个交互页: `machine_dispatches=1` 且 **`errors=[]`** | **`UI-W2-AC` 未签发**。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r48 | scope: 更正 r47（57 页源码无交互） | outcome: **pass**（实证，**非** T-04） | 无产品代码改动 | **更正**: r47 说"57 页报错是我的脚本点 target 0 的盲点"不准确 | 证据链: ①证据 JSON 的 `buttons`/`inputs` 两字段都在，**只有 11 页非空且这 11 页 `machine_dispatches` 全为 1**；报无绑定的 57 页两者确为 `[]`；②源码直查 `widgets/{absolute,alignment,spacing,accordion,alert}.at` 与 `ui/001-helloworld` 的 **`onclick`/`oninput` 计数均为 0** → 纯展示页 | 结论: 57 页的 `event target 0 has no button/input binding` 是**正确且具名**的行为 | 对 `V-AC-WAVE2` 的准确理解: 这 57 页**没有交互面**，"逐页交互证据"对其不适用——应按"该页实际有无交互"分档 | **`UI-W2-AC` 未签发**。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r47 | scope: 71 页产品窗口全量跑 | outcome: **pass**（实证，**非** T-04；结论1 已被 r48 更正） | 无产品代码改动 | 命令: `ace_node_desktop_window --source <page> --script "5:click:0:0" --min-frames 2 --hold-ms 12000`，逐页 71 个 `ok_ac` 页 | 结果（`plan-artifacts/plan-1097/product-window/`）: **68 页有证据（engine=ac、frames>=2）**、**11 页真跑机器派发**、57 页报 `event target 0 has no button/input binding`、3 页 load exit4 | 结论2（3 页入口更严，**只在产品窗口出现**，页级 census 里是通过的）: 011 `expected spacer at bare-tag slot`、024 `no local named self`、038 `view-escape: whole owned element is a view` → 与「W1 已收 ≠ AC 包车道可装载」同性质 | **`UI-W2-AC` 未签发**。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r46 | scope: 真实产品窗口驱动交互 | outcome: **pass**（实证，**非** T-04） | 无产品代码改动 | **实测（产品窗口 `--script`，即 W1 收据同一路径）**: 012-clock → `engine=ac`、**`machine_dispatches=2`**、**`frames_rendered=42`**、`applies=177`，证据 `plan-artifacts/plan-1097/w12.json`（含 `module_sha256`）| 20 条错误全为 `the handler takes 0 value(s), the event carries 1`＝点了带 `str` 载荷的 `SelectTab`，而 **`Str` 载荷拒是 `IF-1068-AC-DESKTOP` 收据已具名边界**（§0 r13）→ 边界内行为，非回归 | **更正 r43/r44/r45**: "交互证据产不出来／需重建视图→动作索引"**不成立**——产品窗口带脚本即可驱动；我自造普查工具失败是因为没走产品窗口的事件泵 | **`UI-W2-AC` 未签发**。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r45 | scope: 交互缺口细化到 button 元素过滤（**结论已被 r46 推翻**） | outcome: 证据（**非** T-04） | 无产品代码改动 | 实测反证: 012-clock 有 41 处 onclick 但 `buttons()` 仍空 | 机制（读码）: `shape.buttons.push` 只在 `else if el.tag == "button"`（`ace_node_desktop.rs:1976`）发生——只有 button 元素进扁平表；`push_script_click_message` 又只查 package frame | 结论（**r46 推翻**）: "需重建视图→动作索引"——实际产品窗口脚本可驱动 | 诚实边界: 本轮补报 counts 的补丁未生效、已复原，无新数据 | **`UI-W2-AC` 未签发**。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r44 | scope: 交互驱动面复核 | outcome: 证据（**非** T-04） | 无产品代码改动 | **更正 r43**: "没有公开的输入驱动 API"错误——`install_script` + `ScriptStep{Click,ClickPage,ClickMessage,Edit,Navigate,Tap}` 是公开的，产品窗口的 `--script` 用的就是它 | 实测: 接到 `install_script` 后，`buttons()`/`inputs()` 在 71 页 `ok_ac` 里**仅 9 页非空**；011-calculator（源码 8 处真实 `onclick`）用 `ClickMessage{"Copy"}` **未命中**、`machine_dispatches` 仍 0 | 根因: `push_script_click_message`（`ace_node_desktop.rs:912`）只在 **package frame** 的动作表查名、依赖 `session.package_frame`；单源组件页没有那份扁平动作表（AC `adopt_engine` 不重建）→ 动作表空 → 静默不派发 | 结论: 逐页交互证据当前**产不出来**；要么让 AC 臂重建动作表，要么把交互证据限定在包车道页面（会改变分母口径）——两者都需先定是否算 T-03 范围 | 未做: AC 动作表重建、62 页真交互、错误/生命周期、T-04/T-09 | **`UI-W2-AC` 未签发**（合同分母 82/104、装载+渲染 71/107、交互 5/71）。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r43 | scope: 取样规则据 W1 先例确定 ＋ tick 驱动尝试作废 | outcome: pass（口径确定）／**失败**（tick 证据无效） | 无产品代码改动 | **好**: 第 4 项不需裁定——W1 台账**逐行**都记了该页自己的交互形态与帧数，T-03 也写"每行复验"→ 先例是**逐页按各自形态** | **坏（作废）**: "声明 tick 就推 8 次 `step()`"产出 `tick20ms x8, state_changed=false`——`step()` **只递增 `self.tick_no`**、不消费定时器，**`window-p7.json` 的 tick 行全部无效** | 有效交互仍只有 r42 的 **5 页** | **待更正项**: "没有公开驱动 API"（r44 已更正） | **`UI-W2-AC` 未签发**（合同分母 82/104、装载+渲染 71/107、交互 5/71）。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r42 | scope: 交互证据首测 | outcome: pass（证据，**非** T-04 复核） | 无产品代码改动 | 方法: 每页 `push_event(0,0)` + 2×`step()`，比较 `machine_dispatches` | 结果 `window-p6.json`（71 `ok_ac`）: 声明按钮 **9** 页；点击后 `0→1` 真跑机器码 **5** 页（ace-node-counter／alertdialog／combobox／datatable／sidebar）；`0→0` 文档页 4 页；**无按钮 62 页** | 暴露: 多数 W1 页的交互不在按钮上，"点第一个按钮"只覆盖 9/71 | 边界: 5 页是真实交互证据，但**不能代表 71 页** | 未做: 62 页交互、错误/生命周期、36 页拒绝归口、T-04/T-09 | **`UI-W2-AC` 未签发**（合同分母 82/104、装载+渲染 71/107、交互 5/71）。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r41 | scope: 真帧证据产出路径打通 | outcome: pass（工具/证据，**非** T-04 复核） | 无产品代码改动 | **更正 r36/r37**: "非交互会话不可产出真帧"不准确——`frames_rendered` 的递增点在 `Component::view`（普通函数，不需窗口/事件循环），我此前只走 `open()`+`step()`、从未调 `view()` | 方法: 零大小 `AceNodeDesktopWindow.view()` + 前后 `NODE_DESKTOP_FRAMES` 差值 | 结果 `window-p5.json`: **71 `ok_ac`、71 页全部 >=1 帧、帧数 0 的页 = 0**、`ok_not_ac=0`；每页独立累加（001 total=1／014 total=5／024 total=6）且读回真实 AC 状态 | 意义: V-AC-WAVE2 的"同一 Iced 渲染"对 71 页有可复现证据 | 印证: `ace_node_desktop_ac` 从不调 `view()`、不断言帧 → 真帧证据从未被收录 | 未做: 逐页交互、错误/生命周期、36 页拒绝归口、T-04/T-09 | **`UI-W2-AC` 未签发**（合同分母 82/104、装载+渲染 71/107）。


2026-12-01 stage: goal | plan_id: PLAN-1097 | plan_revision: r40 | scope: 更正 r39 归因（017/021 是 store 字段） | outcome: blocked（验收边界待裁定） | 无代码改动 | **更正**: `st_contacts`/`st_current` 来自 `chat_store.at:14` 的 `store ChatStore { model { var contacts = [] } }` 与 `blog_store.at:8` 的 `var current ?Article = None`——是 **store 的 model 字段**，缺口在 **store 投影面**（PLAN-1166 线），不在组件 `model_type`；r39 的"组件车道拼写缺口"归因作废 | 017 另叠 B 层: `contacts` 由 `Http.get_json(...)` 填充 → 即便 store 修好仍停 `http.client/1`（PLAN-1172），**不会因 D-1097-27 转绿** | 附带核实: 003 在 W1 台账**已收**（`--source` 入口）但 AC 包车道报 `widget-view-unsupported`（`oninput: () => {…}` 内联 lambda）→ **W1 已收 ≠ AC 包车道可装载**，W2 须按 AC 入口重收 | 修正后拆分: 8 页 = **2 store 投影（D-1097-27，017 另需 B 层）＋ 6 视图/未来值能力面** | 未做: store 投影修法、分母改写；T-04/T-09 挂起 | **`UI-W2-AC` 未签发**（合同分母 82/104、AC 装载层 71/107、真帧 0） | next: user（裁定 D-1097-26、D-1097-27、其余 16 页归属、分母是否按 104 记账）。

2026-12-01 stage: goal | plan_id: PLAN-1097 | plan_revision: r39 | scope: 8 页"组件前门"逐条取完整首错 | outcome: blocked（验收边界待裁定，**归因已被 r40 更正**） | 无代码改动 | 完整首错: 017=`st_contacts is []`、021=`st_current is ?Article`、003/005 `widget-view-unsupported`、026 `view-escape`+`move-required`、027 `unknown module auto`、029 `move-required`×3、031-image `clone on future` | 影响: 8 页拆成 2 ＋ 6（**r40 更正为 store 投影面**）| 未做: D-1097-27 修法、分母正式改写；T-04/T-09 挂起 | **`UI-W2-AC` 未签发**（合同分母 82/104、AC 装载层 71/107、真帧 0）。


2026-12-01 stage: goal | plan_id: PLAN-1097 | plan_revision: r38 | scope: 分母口径更正（107 → 104） | outcome: blocked（验收边界待裁定） | 无代码改动 | **更正**: 合同分母是 **104**（35 示例 ＋ 70 页，`025-sys-monitor` 按 2026-11-27 用户裁定具名移出——见 `m2-autoui.md` §14 台账与 985 §0 r42「36 示例按 35 计」）；census 的 107 多算了 3 个：`ace-hello-minimal`/`ace-node-counter` 是 **AC 线 fixture**（非 W1 示例）＋ 025 已裁定移出 | **真实进度 82/104**（非 84/107）：两 fixture 都过 → 分子多算 2；025 本就失败 → 移出不改变分子 | 22 页未通过归口: 组件前门 8（003/005/017/021/026/027/029/031-image）、D-1097-11 4（015/019/022/023）、D-1097-23 4（018/020/030/041）、PLAN-1172 2（032/code-editor）、D-1097-26 2（filetree/treeview）、D-1097-24 1（028）、D-1097-25 1（031-paint） | 口径: 分母正式改写属验收边界，未擅自改；T-04/T-09 挂起 | **`UI-W2-AC` 未签发**（合同分母 82/104、AC 装载层 71/107、真帧 0） | next: user（裁定 D-1097-26 立项/排除、其余 20 页归属、分母是否按 104 记账）。


2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r37 | scope: 逐页真窗普查工具 + 一处真实 panic 修复 | outcome: pass（切片就绪，**非** T-04 复核） | auto-ui 提交 `5c355db3` | **口径更正**: 取样口径**不是**待裁项——合同三处都写"全量/全部"（T-03 对账、985 W2 接收、V-AC-WAVE2） | 修复: `adopt_engine` 索引空 `last_states` 越界 panic（`ace_node_desktop.rs:3001`；包车道 checked view 下 `last_states` 为空）→ 补齐到 identity 数；001 修前 panic、修后 `ok_ac` | evidence: `window-p4.json` **71/107 `ok_ac`**、`ok_not_ac=0`、13 页"页级过/真窗不过"、**0 页反向**（严格子集）；`ace_node_desktop_ac` **20/20** 不变 | **边界（不作完成证据）**: `frames_rendered` 恒 0——无 Iced 事件循环，本普查只证"装载+AC 引擎+状态读回"，**不证**真帧/交互 | 未做: 真 Iced 帧与交互（需交互桌面）；T-04/T-09 | **`UI-W2-AC` 未签发**（页级 84/107、装载层 71/107、真帧 0） | next: 真帧证据需交互桌面；D-1097-26 与其余页面归属仍待裁定。


2026-12-01 stage: goal | plan_id: PLAN-1097 | plan_revision: r36 | scope: 真窗证据量化（V-AC-WAVE2 第二半） | outcome: blocked（等用户裁定验收边界） | 无代码改动 | 实测: `ace_node_desktop_ac` **20/20**（prepared 环境；**r28/r30 已记录，本轮仅复确认，不算推进**）；真窗套件只引用 4 源，其中 003 在 census 仍失败且其用例**未断言 `engine=ac`**（读的是 AV 状态）→ 84 通过页里**仅 3 页有真窗引用、81 页没有** | 口径更正: 不得据"003 在真窗测试里装载成功"把 003 记为通过；census 判定正确 | 结论: 即使 107 分母清零，`V-AC-WAVE2` 的"同一 Iced 窗口/交互/错误/生命周期"仍缺 81 页，与页级同量级 | 未做: 81 页真窗、任何排除、§8 扩写、分母调整；T-04/T-09 挂起 | **`UI-W2-AC` 未签发**（页级 84/107、真窗 3/84） | next: user（裁定 D-1097-26 立项/排除、其余 21 页归属；取样口径已由合同确定为全量）。


2026-12-01 stage: goal | plan_id: PLAN-1097 | plan_revision: r35 | scope: D-1097-26 根因实测 + L2 设计（Design 69 r1） | outcome: blocked（等用户裁定） | 无代码改动 | 实测: `ACE_DUMP_MIR` 链 `ListNew(40)` → `DynPack(19)` → `ObjectNew` → `DynPack(20)` → `DynTake(ty=7)` → `Aggregate`，拒在最后一跳；两处根因＝resolver 的 `Object(Dyn)` 单元素型 ＋ 运行期 `DynType` 有限物化树 | 设计: Design 69（已登记 `00-intro.md`），A/B/C 三路线，建议 B 另立计划 | 裁定: 已问用户「立项 or 具名排除」，**未获答复**（不视为拒绝，未臆造偏好） | 合同事实: §8 现有边界不含递归记录，排除须扩写 §8（合同变更）；treeview/filetree 在已签发 W1 的 70 Widgets 分母内 | 未做: 排除、§8 扩写、任何分母调整；T-04/T-09 仍挂起 | **`UI-W2-AC` 未签发**（84/107） | next: user（裁定 D-1097-26 走立项还是排除）。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r34 | scope: T-03f（`List<T>` 模型字段解析；D-1097-16 构造层关闭） | outcome: pass（切片就绪，**非** T-04 复核） | worktree: `D:/autostack/.wt/lang-1097/auto-lang`，树 clean（提交 `e3a29da70a`） | task_ids: T-03（部分） | 关闭: **D-1097-16 构造层**（载体层 r70） | 新登记: **D-1097-26**（递归记录经 `List` 自引用不在 Dyn 可擦除闭包内） | evidence: `ace-core::a_list_generic_model_field_keeps_its_declared_element`（`List<Row>`/`List<int>` 正例＋`field_ann`/`model_list_type` 都不解析该拼写的负控；撤分支即具名拒）；`cargo t ace-native` **438/415/23**（红集＝基线）；`ace-core --lib` **129/2**（+1 新用例，2 红为既有 6021/6071）；WAVE2 p34 **84/107**、无页转红、treeview+filetree 首错前移 | 未交: 23 页能力面（4 future＝D-1097-11、4 包单元 widget＝D-1097-23、4 组件前门、3 B 层 PLAN-1172、1 D-1097-24、1 D-1097-25、2 D-1097-26、4 单页）；T-04/T-09 | **`UI-W2-AC` 未签发** | next: D-1097-26 需先出设计（Dyn 承载的递归值型），是 L2 级决策；其后 D-1097-24/25 同面合并；D-1097-17 归 PLAN-1165。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r33 | scope: T-03e（列表元素读改走 Cell 桥；D-1097-15 缺口 2 关闭） | outcome: pass（切片就绪，**非** T-04 复核） | worktree: `D:/autostack/.wt/lang-1097/auto-lang`，树 clean（提交 `cbb1b92ad4`） | task_ids: T-03（部分） | 关闭: **D-1097-15**（缺口 1 r69 ＋ 缺口 2 本轮） | 新登记: **D-1097-24**（028 状态根 `dyn` 元素，与 D-1097-14 同族）、**D-1097-25**（031 `TextDisplay` 遇 `Dyn` 槽；`ACE_DUMP_MIR` 实查，与 24 同面） | evidence: `acmod_package_lane::a_dynamic_list_element_reads_into_an_owned_text_cell`（包 fn 收裸 `List`，即 031 的 `px_node` 形状；撤臂即红在原始 `T-01b2`——owned `[]str` 夹具到不了该臂，已删）；`cargo t ace-native` **438/415/23**（红集＝基线，无新增）；WAVE2 p33 **84/107**、无页转红、两页首错前移 | 未交: 23 页能力面（4 future＝D-1097-11、4 包单元 widget＝D-1097-23、4 组件前门、3 B 层 PLAN-1172、1 D-1097-24、1 D-1097-25、2 D-1097-16、4 单页）；T-04/T-09 | **`UI-W2-AC` 未签发** | next: D-1097-24/25 合并为 dyn 元素能力计划（需立项）→ D-1097-16 构造层 → 其余能力面。

2026-12-01 stage: work | plan_id: PLAN-1097 | plan_revision: r32 | scope: T-03d（`av.text.case/1` 进 AC 状态车道；重基线到 master `0072d136d3`） | outcome: pass（切片就绪，**非** T-04 复核） | worktree: `D:/autostack/.wt/lang-1097/{auto-lang,auto-ui}`，两仓已 merge master，树 clean（提交 `48c7f5e4d3`） | task_ids: T-03（部分） | 关闭: **D-1097-22**（本轮修）；**D-1097-21**（PLAN-1170 T-05 已修，本轮复验后关闭） | evidence: `t03d_lowercase_full_unicode_sweep`（全 Unicode 对 `str::to_lowercase`，含 Final_Sigma `AΣΣ`／`ΟΔΟΣ`）、`the_case_instructions_lower_on_the_stateful_lane`（真 PE，撤臂即红在原始 `av.text.case/1`）；`cargo t ace-native` 437/414/23 红（红集＝D-1129-06 ×22 + D-1142-05 ×1，无新增）；WAVE2 p30 **84/107**，与 p25 同集合、无转红 | 未交: 剩余 23 页能力面（4 future＝D-1097-11、4 包单元 widget、4 组件前门、3 B 层 PLAN-1172、2 D-1097-15 缺口 2、2 D-1097-16、其余 4）；T-04/T-09 | **`UI-W2-AC` 未签发** | next: T-03 继续清页（先 D-1097-15 缺口 2 / D-1097-17 运行期门槛），或按用户裁定。

2026-12-01 stage: new | plan_id: PLAN-1097 | plan_revision: r31 | scope: B 层专项交接 | PLAN-1172 已立项。T-03 负责全量原页复验，T-04/T-09 待原验收齐。本次更新计划与依赖说明。

2026-12-01 stage: merge | plan_id: PLAN-1097 | plan_revision: r30 | scope: T-03c（AC-HOST A 层，模块内 JSON 值服务）阶段落主，非归档 | outcome: pass | master: auto-lang **`c865bf73e9`**（合并 `plan-1097-dev@0c302a5010`，含 `6ae23f27c5` 实现＋`c63f8d13c1` 修复，auto-ui 无改动） | gate: **合并后 master 树实跑**——`cargo t ace-native` **401 run / 378 过 / 23 红 / 19 skipped**（红集＝基线：22 `sched_m2_1067`＝D-1129-06、1 `console_out_native_1041`＝D-1142-05；`acmod_json_lane` 11/11、`acmod_package_lane` 7/7 在内）；master 代码与门禁验证过的分支尖端逐文件一致。落主前在合并后的分支树上另跑：`cargo t ace-av` 2002/1981/21（20 条外部工具链环境红＋1 条 master 既有红 D-1097-19）、`ace-core --lib` 128 过/2 红（基线对）。冻结提交上另有两条**隔离重放绿**的环境红：`audit1032_ntx_02…`（`拒绝访问 os error 5`，经 prepared 工具环境重放 PASS）与 `sys973_v03…`（wall budget） | 设计: Design 67 r1 评审 `needs_revision`（`core` 浮点优先、`stringify` 容量契约）→ r2 修订 → 用户裁定实施 A 层；实施回填 §4.6 | 复审: 本行为阶段合入门，非 T-04 独立复核（T-04/T-09 仍按 r49 用户裁定挂起） | spec 增量: 无新增（Design 67 §4.6 为实施回填；`native-instance-state.md` 等规范待 B 层或 T-04 时一并沉淀） | 页级: WAVE2 p25 84/107 持平、无页转红；028/025 越过 json 段 | worktree: `D:/autostack/.wt/lang-1097/{auto-lang,auto-ui}` 保留，已折叠 master | 未 push | next: D-1097-17（运行期门槛，归 PLAN-1165 的 epoch 队列设计）／D-1097-21（028 当前首错）／B 层设计另立计划。

2026-12-01 stage: merge | plan_id: PLAN-1097 | plan_revision: r28 | scope: r64 以来的阶段积压合入（19 auto-lang 提交 ＋ 8 auto-ui 提交，非归档） | outcome: pass | master: auto-lang **`7c1ae6baf8`**、auto-ui **`de91ee4a`** | gate: **合并后 master 树实跑**——auto-lang `cargo t ace-native` **390 run / 367 过 / 23 红 / 19 skipped**（红集＝22 `sched_m2_1067`＝D-1129-06 ＋ 1 `conformance`＝D-1142-05，基线不变）；auto-ui `ace_node_desktop_ac` **20/20**（单线程，provider 与 prepared 工件齐备后；首次 7 红全为 `prepared Rust provider missing or stale`，即环境未准备，`--prep-only` 后转绿）；`ace-core --lib` 126 过 / 2 红（`source::packages::*` 两条 master 既有红，KNOWN-DEBT 6021/6071） | 冲突: 仅 auto-lang `native/src/lower.rs` 两处**加法型**冲突（参数侧 `List` vs `RecordView`、结果侧 `List` vs `Unit if Language`），两臂全留，合并后 `cargo check` 警告画像与 master 逐项一致（31 同类别） | 复审: 本行为阶段合入门，非 T-04 独立复核（T-04/T-09 仍按 r49 用户裁定挂起） | spec 增量: 无新增（沿用 `component-loadable-module.md`、`m2-ac-guest-host.md`） | worktree: `D:/autostack/.wt/lang-1097/{auto-lang,auto-ui}` 保留，已折叠 master | 未 push | next: AC-HOST 服务面设计（D-1097-13）或按用户裁定继续清页。

2026-11-29 stage: merge | plan_id: PLAN-1097 | plan_revision: r13 | scope: T-02 完成（阶段落主，非归档） | outcome: pass | master: auto-lang **`d8f2eec80`**、auto-ui **`9546befe`** | receipt: **`IF-1068-AC-DESKTOP` 已签**（边界见 §0 r13） | gate: 合并后 master 树 `acmod_loadable_module` 13、`acmod_publish` 3、`ace_node_desktop_ac` 12 全过；`cargo t ace-native` 348/325、`cargo t ace-av` 1965/1945（红项＝已登记基线/环境） | 复审: 宿主切片 4 轮 + 增量第 5 轮 pass（findings I-1097-01 已修、I-02/I-03 留档） | spec 增量: `component-loadable-module.md`（静态准入、thunk、载荷边界）、`m2-ac-guest-host.md` | worktree: 保留并快进到 `d8f2eec80`／`9546befe` | 未 push | next: T-01 逐页复验与 T-03（Q-1097-04）。

2026-11-29 stage: merge | plan_id: PLAN-1097 | plan_revision: r12 | scope: T-02 宿主侧切片（阶段落主，非归档） | outcome: pass | master: auto-ui **`cfc9b9ee`**、auto-lang **`7a58e9f1b`** | receipt: V-AC-DESKTOP 的 002 一腿已交；`IF-1068-AC-DESKTOP` **未签发** | gate: 合并后树 `acmod_loadable_module`+`acmod_publish` 15/15、`ace_node_desktop_ac` 9/9；落主前 `cargo t ace-native` 在 `3fc0b8cf6`（同 native 代码）324/347、23 红＝D-1129-06（22）+ D-1142-05（1）；AV 控制面 5 例绿；真窗见 §0 r12 | 复审: 宿主切片四轮，findings 见 1161 §9 | spec 增量: `docs/specs/ace-migration/m2-ac-guest-host.md`（新）、`component-loadable-module.md` §3a／§9 | 合并后 master 树（auto-lang `b6cb4e092`）`cargo t ace-native`：347 run／324 过／23 红（同上两项基线）／19 skipped，77.4s；`acmod` 12 例全过（`t-ace-native-r10/`）。worktree: 保留并快进到各自 master；同组新增游离 `auto-web` 树 | 未 push | next: user（Q-1097-04／05）。

2026-11-29 stage: work | plan_id: PLAN-1097 | plan_revision: r12 | round: 8 | outcome: pass（T-02 宿主侧切片就绪） | worktree: `D:/autostack/.wt/lang-1097/{auto-lang,auto-ui}`（两仓 `plan-1097-dev`） | task_ids: T-02（部分） | 机器上并发：期间他会话有 `cargo build/test`，组运行耗时 36→245s 波动 | next: review。

2026-11-29 stage: review | plan_id: PLAN-1097 | plan_revision: r11 | round: 4（编译器侧切片 `d1ca52ab0`） | from: work | outcome: **pass**（4 条不阻断备注） | findings: R-1097-25..28（见 §0 r11，未修）。R-22／23／24 关闭；复审人自枚举 `publish_pair` 10 条分支，仅 R-27 一条极罕见分支可静默丢旧回执。复验：两套 14 例全过、r7 组运行数字与声称一致、clippy 切片文件仅既有行诊断。| next: merge（阶段合入）。

2026-11-29 stage: merge | plan_id: PLAN-1097 | plan_revision: r11 | scope: T-02 编译器侧切片（阶段落主，非归档） | outcome: pass | master: **`c96781599`**（合并 `plan-1097-dev@d1ca52ab0`，5 提交） | receipt: **未签发** `IF-1068-AC-DESKTOP`（待 1161 的真窗口证据） | gate: `cargo t ace-native` 323/346、23 红＝D-1129-06（22）+ D-1142-05（1）；`cargo t ace-av` 1943/1959、16 红＝外部工具链准备产物缺失（15）+ 并发墙钟超时（1，隔离重放 2/2 绿）| spec 增量: 新 `docs/specs/auto-ac/component-loadable-module.md`；`native-backend-and-retirement.md` 增「PLAN-1097：可加载模块通道」| worktree: 保留并快进到 `c96781599`；plan-artifacts/plan-1097 保留 | 未 push | next: user（Q-1097-04；1161 是否开工）。

2026-11-29 stage: review | plan_id: PLAN-1097 | plan_revision: r10 | round: 3（`25e06b529`） | from: work | outcome: **needs_fix**（1 应修 + 2 备注） | findings: R-1097-22（发布在两条失败分支丢旧回执：新回执改名失败时撤销无物可撤、回滚被判失败却不尝试放回；模块改名失败且撤新回执失败）；R-1097-23（同 stem 并发构建不串行，备注）；R-1097-24（导出目录声明大小过小，备注）。r2 的 6 条：R-17/18/19/20 关闭、R-21 本仓部分关闭、R-16 部分关闭。复审人实测：Windows 上对已映射模块替换失败（winerror 5），`acmod_rebuild_over_a_mapped_module…` 走「保留上一对」分支且对错误实现有效。| next: work（先诊断）。

2026-11-29 stage: review | plan_id: PLAN-1097 | plan_revision: r10 | round: 2（`2ce8c8148`） | from: work | outcome: **needs_fix**（2 应修 + 4 备注） | findings: R-1097-16..21（见 §0 r10 表）。r1 的 15 条：13 关闭、R-05/R-07/R-10 部分关闭。| next: work。

2026-11-29 stage: work | plan_id: PLAN-1097 | plan_revision: r10 | round: 7 | outcome: pass（修复就绪，**未经第四轮复审**） | status: executing | worktree: `D:/autostack/.wt/lang-1097/auto-lang`（`plan-1097-dev`，base `d73215390`，code `d1ca52ab0`，树 clean） | task_ids: T-02（部分） | check → finding：R-22 → `tests/acmod_publish.rs` 三例（真实文件系统快乐路径；每个单点失败；回到原状失败时指明残留并保留旧回执）；R-23 → `acmod.rs` 进程级 `PUBLISH_LOCK` + 规范 §3；R-24 → `acmod_load.rs` 导出目录大小下限 + `acmod_pe_reader_treats_the_image_as_untrusted`；R-16/18/19/20 → `acmod_rebuild_over_a_mapped_module_keeps_one_consistent_pair` 与重写的前缀／位翻转／符号负控。 | 诊断: 见 §0 r10「三轮上限处的诊断」。| evidence: 定向套件 11+3 全过；`cargo t ace-native` 在 `d1ca52ab0` 上 323/346 过、23 红＝D-1129-06（22）+ D-1142-05（1）、19 skipped，36.4s；clippy 全目标切片文件零诊断；rustfmt 干净。| 未交: 第四轮独立复审；阶段合入；`ace-av` 等下游消费者组；Linux 编译（R-13 守卫仅照搬 `link_only` 形式）；R-21 中 AutoUI 仓宿主文件引用未经复审人核对。 | next: user（Q-1097-03／04）。

2026-11-29 stage: review | plan_id: PLAN-1097 | plan_revision: r9 | round: 1（编译器侧切片 `433c79034`） | from: work | outcome: **needs_fix**（无阻断项） | findings: R-1097-01..15（should-fix 11、note 4） ——真实缺陷：PE 读取器未上界（独立复现：`NumberOfNames=0xFFFFFFFF` 触发 103GB 分配并中止）、`symbol()` 裸指针无生命周期、并发构建共用暂存目录、CLI 测试可触发运行时构建、无输入上限、被拒产物残留／空指纹回执；声明强于代码：`symbol()` 不查回执、负控 (g) 空过、转发器与延迟加载未检、回执键未校验、缺 `cfg(windows)` 守卫；证据：r8 的 23 红中 1 例误归因、组运行早于提交、clippy 结论不可复现；未披露的合同差额 5 组。| next: work（修复后交 r2）。

2026-11-29 stage: work | plan_id: PLAN-1097 | plan_revision: r9 | round: 5 | outcome: pass（修复就绪，交复审 r2） | status: executing | worktree: `D:/autostack/.wt/lang-1097/auto-lang`（`plan-1097-dev`，base `d73215390`，code `433c79034` → `2ce8c8148`，树 clean） | task_ids: T-02（部分）、T-01（部分） | check → finding：R-01/05 → `acmod_pe_reader_treats_the_image_as_untrusted`、`acmod_forwarded_export_is_refused_with_a_matching_fingerprint`；R-02/03/04 → `acmod_negative_controls_reject_before_any_call`（(b)(g) 重写）；R-06 → `acmod_incomplete_receipts_are_a_named_rejection`；R-07/09/10/15 → `acmod_counter_module_receipt_matches_pe_exports`（目录只有两件）+ `acmod_build_rejections_name_their_subject_and_leave_no_product`；R-08 + 别名 → `ac_native_build_module_publishes_a_loadable_module`；R-12/13/14 → 代码与规范（无行为用例）。 | evidence: 定向套件 10/10（1.06s）；`cargo t ace-native` 在 `2ce8c8148` 上 319/342 过、23 红＝D-1129-06（22）+ D-1142-05（1）、19 skipped，44.1s；rustfmt 干净；clippy 见 §0 r9。原始输出 `plan-artifacts/plan-1097/t-ace-native-r4/`、`clippy-r2.log`。| 未交: 复审 r2 结论；阶段合入；V-1160-AV-CONTROL（`ace-av` 组未跑：本切片只改 `crates/native`，未触共享 lowering/前门；`ace-av` 依赖 `ace-native` crate，合入前由 merge 的受影响并集承担）；Linux 编译（R-13 守卫仅按`link_only` 形式照搬，未在 Linux 上编译）。| next: review（r2）。

2026-11-29 stage: work | plan_id: PLAN-1097 | plan_revision: r8 | round: 4 | outcome: pass（T-02 编译器侧切片，未交整体） | status: executing | worktree: `D:/autostack/.wt/lang-1097/auto-lang`（`plan-1097-dev`，base `d73215390`，code `433c79034`，树 clean） | dependency_revisions: auto-lang master `b1df7a8f5`（未合入，树落后 5 个文档提交）；文本运行时库 blake3 `877557e9c0cffd77…`（worktree 内 `target/runtime-release/ac_text_runtime.lib`） | task_ids: T-02（部分） | evidence: 新增 7 例全 PASS（`acmod_loadable_module`，单例 0.19–1.03s，套件 5.1s/4.1s 两次）；`cargo t ace-native` 316/339 过、23 红＝D-1129-06（22）+ D-1142-05（1）基线存量、19 跳过，36.4s；clippy 对新增代码无告警；rustfmt 对新增/触及文件干净。**oracle 判别力**：轨迹用例以真调用读回，两实例用例在"同路径"条件下由 `acmod_same_path…` 给出相反事实（cell 地址相等、状态共享），即状态实现写错时两者不能同时通过；负控七条各自具名拒。原始输出 `D:/autostack/plan-artifacts/plan-1097/t-ace-native-{prep,r2,r3}.log`（合入时折叠删除）。**机器上并发**：准备前有他会话 `cargo build --release -p ace-av --bin av-worker`（等待 295s 至静默）；组运行期间他会话在跑 `ace-av import_fixture_1148` 与 `auto-shell` 测试。 | 未交: 宿主侧派发面（1161）、文本叶出口机器调用（Q-63-03）、带载荷 handler/多 cell/浮点字段的读回用例、独立复审与阶段合入 | next: review（对本切片做独立复审）→ 1161 宿主侧 → T-02 取 V-AC-DESKTOP/OWNER。

2026-11-29 stage: work | plan_id: PLAN-1097 | plan_revision: r7 | round: 3 | outcome: blocked（仅 T-02 及其下游） | status: executing | worktree: `D:/autostack/.wt/lang-1097/auto-lang`（`plan-1097-dev` @ `d73215390`，落后 master 5 个文档提交；`.git` 指针原为 WSL 路径 `/mnt/d/...`，本轮改回 `D:/autostack/auto-lang/.git/worktrees/auto-lang20`） | commit: 工作区簿记 | task_ids: T-02 及其下游 | evidence: 985 §9 r42 签发行与终账行（master `b1df7a8f5`）实读核对；1160/1161 frontmatter 均 `status: drafting`、0/6。**树内发现未提交、未登记的 T-02 WIP**（mtime 2026-11-29 15:24–15:28，r6 簿记之后，上一会话中断遗留）：`experimental/ace/crates/native/src/acmod.rs`（新，385 行，文件头自标 `PLAN-1097 T-02`，可加载模块 lowering＋导出表）、`src/link_driver.rs`（+124，`link_dll`：`/DLL /NOENTRY`）、`src/emit.rs`（+37）、`src/lib.rs`（+1）、`examples/acmod_probe.rs`（新，89 行探针）。内容落在 1160 T-02～T-04 的范围，与 r6「T-02 等 1160→1161 合入」的口径不一致；本轮未改动、未提交、未构建这些文件，处置待用户裁定。 | next: user。本轮未改产品代码、未跑固定组、未签收据。

2026-11-29 stage: goal | plan_id: PLAN-1097 | plan_revision: r6 | round: 2 | from: work | outcome: pass（设计/拆分交接） | status: executing | worktree: 未建（仅设计文档、计划簿记与探针） | commit: `fcf517980` | next: user（等 1160→1161 合入后回本计划 T-02；T-03 仍等 985 `UI-W1-AV`）。本轮按用户裁定落 Design 63 并按 L2 拆 1160/1161；未改产品代码、未跑固定组、未签收据。

2026-11-29 stage: goal | plan_id: PLAN-1097 | plan_revision: r6 | round: 1 | from: work（T-01 事实冻结） | outcome: blocked | status: executing | worktree: 未建（本轮仅实测探针与计划簿记，无产品代码改动） | commit: 工作区未提交 | next: user。本轮实跑：`ac-native` 五 profile 对最小 Node Counter 全 exit 1（`text source.syntax: expected fn, found node`）；AV 控制 `p980_node_desktop_counter_trajectory_and_two_instance_ratio` exit 0（0.18s）。结论：AC 编译器侧三接缝（前门准入／组件 MIR→native／host→guest 机器派发）缺一即不可跑，宿主其余面可复用；T-03 另受 985 `UI-W1-AV` 未签发阻塞。

- 2026-11-29 r6 工作轮。T-01 冻结源/入口/CLI+产物/两侧 ABI/AV 独立预期并建逐页表；T-02 首轮探测定位共用阻塞并提议专项立项。未改产品代码、未签收据、未跑固定组（仅 AC CLI 探针与 AV 定向控制）。

- 2026-11-29 r5 规划修订。增补 T-01/T-02 宿主阶段交付、与 1159 的并行条件、逐页差额及 1144 交接。T-03 取 985 正式 W1 收据及最小宿主收据。当前仍为草案 0/5，实施与实跑待执行。

- 2026-11-19 r3规划交接：明确AV路线只选AV，非AV#ignore由本目标实施阶段逐项恢复；原任务/状态/进度、完整门与原预期保持，本轮没有实现或运行。

- 2026-11-19 r2：`stage: new/revision`，`outcome: pass`（规划静态预检），`next: work`待后续指令/所需来源。新增FC/V-FC-CONSUMER/AC-FC，原T-01/T-02/T-03补接同源语言/迁移合同，任务/进度不变；未移动用例、修改expected、运行或合入。

2026-11-19 草案接手原 1068 T-04。W2 与三端最终验收分属不同计划，原检查尚待执行。

## 10. 待澄清事项

### Q-1097-01（T-02 前置，2026-11-29 已裁定）

AC 宿主阶段（`IF-1068-AC-DESKTOP`）的前置不是"接机器函数"，而是要补三件编译器侧接缝：
① 组件程序到 native 的产品通道；② 可加载模块与调用方状态根；③ in-process、可承载
`Str` 与实例状态的 host→guest 机器派发面。用户 2026-11-29 裁定先出架构设计再拆专项：
[Design 63](../design/63-ac-autoui-native-host-seam.md) 已入册（§7 留 Q-63-01～04），
拆分 [1160](archive/1160-ac-component-loadable-module.md) 与 [1161](archive/1161-ac-guest-host-dispatch.md)。
T-02 的启动条件改为"1160 合入 + 1161 合入"，本计划消费其收据取 V-AC-DESKTOP/OWNER。

**2026-11-29 r8 更新**：用户裁定编译器侧接缝（1160 范围）直接在 1097 内做，1160 归档并入本计划
T-02。三接缝现状：① 组件程序到 native 的产品通道 **已交**（`acmod::build` / `ac-native build-module`）；
② 可加载模块与状态 **以 `state.mode: module` 交付**（每实例一份模块文件即隔离；B1 状态根作首参
未实现，见 §0 r8）；③ host→guest 机器派发面 —— 编译器侧的导出入口与回执机器帧已交，**进程内
派发、实例生命周期、ui980 效果面归 [1161](archive/1161-ac-guest-host-dispatch.md)**（未做）。r6 记的
"前门准入"缺口不成立（见 §0 r8 更正）。

### Q-1097-02（阻塞 T-03/T-04/T-09，外部条件）——**2026-11-29 r7 关闭**

r41 时 `UI-W1-AV` 因画廊首页 `index`（D-985-W1-06）未收而不签发。r42（2026-11-29）由
[1162](archive/1162-age-view-text-leaf-attr-literal-body.md) 补齐 index（实现 `28a636eb5`、复审补丁
`8610fcff7`），985 终账 **35/35 示例、70/70 Widgets 页**，`UI-W1-AV` **已签发**，D-985-W1-06 关闭；
逐行 canonical 台账见 `m2-autoui.md` §14「W1 分母逐行台账」。T-03 的 W1 入口条件按原顺序成立，
局部 W2 探测的例外路径作废。T-03 现唯一前置为 T-02 的正式 `IF-1068-AC-DESKTOP`（见 Q-1097-01）。

由 T-01 按当前 CLI 和 SDK 冻结真实 AC 选择器、产物及宿主 ABI，录入当时的正式来源（r6 已完成，见 §5）。

### Q-1097-03（待用户裁定，2026-11-29）编译器侧切片的复审与阶段合入

自动"复审—修复"循环已满三轮（r1／r2／r3 均 needs_fix，逐轮收敛：15 条 → 2 应修 → 1 应修），按规程
不再自动发起第四轮。`d1ca52ab0` 上的 r3 修复（发布逐分支恢复、进程级发布锁、导出目录大小下限）
**未经独立复审**。需要裁定：(a) 对 `d1ca52ab0` 再做一轮独立复审，pass 后阶段合入 master；
或 (b) 直接阶段合入（风险：发布路径的三条修复只有我这边的测试证据）；或 (c) 暂不合入，先做宿主侧。
推荐 (a)。合入前拟执行下游消费者组 `ace-av`（V-1160-AV-CONTROL）。

**2026-11-29 r11 关闭**：已执行 (a)——r4 pass 后跑 `ace-av`，阶段合入 master `c96781599`。用户未就本轮提问作答，依先前裁定与计划合同执行；如需撤回，`git revert -m 1 c96781599` 可整体回退。

### Q-1097-04（r14 裁定，2026-11-29）`str` 状态载体专项

r13 的 107 输入复跑中，73 个首错为状态载体（D-1097-01），15 个首错为 `use`（D-1097-03）。
D-1097-01 单独立项，采用先设计、再定实施计划的顺序。B1 和 owned 状态纳入同一设计，文本优先，
record 形状按正式原页核实际所需。T-03 消费正式状态交付，按原分母、入口和预期复验完整 W2。

### Q-1097-05（待用户裁定，2026-11-29）`IF-1068-AC-DESKTOP` 是否按当前边界签发

T-02 的合同是"跑通原中文函数和 002 Node Counter，取 V-AC-DESKTOP/OWNER 证据……签发 `IF-1068-AC-DESKTOP`"。现状：002 一腿在真实窗口成立；① "原 Hello／function 中文"是无 `model` 的静态组件，被组件前门以 `component-shape` 拒（与 W1 里 6 页同因，D-1097-04）；② OWNER 的借用／owned 输入与权限撤销没有 AC 臂单测（会话与权限面与 AV 臂共用同一段宿主代码）。可选：(a) 等两腿补齐再签；(b) 按当前边界签发并在收据里具名写出两条未交；(c) 不签，等 D-1097-01 一并解决。推荐 (a)——先补 D-1097-04（静态组件的模块形态只需 init＋文本 thunk，范围小）。

**2026-11-29 r13 关闭**：按 (a) 补齐——静态组件走 AC 专用准入（strict 入口不变），Hello／`你好 Auto`
在真实窗口由机器码求值；OWNER 的借用输入以"标量载荷接通、`Str` 载荷具名拒"的边界交付，权限撤销已验。
`IF-1068-AC-DESKTOP` 据此签发，边界具名（`Str` 载荷、`Str`/record 状态 cell、标量载荷的窗口产者）。

2026-11-30 stage: work | plan_id: PLAN-1097 | plan_revision: r16 | outcome: 依赖收据（PLAN-1165 状态能力落主）＋T-03 重基线（161 组件页 81 成功，str 载体首错归零） | next: work（T-03 逐页回填：slot 17／structure 7／lowering 2；`use` 50 归 D-1097-03）

2026-11-30 stage: work | plan_id: PLAN-1097 | plan_revision: r17 | outcome: T-03 回填①——状态化车道数值载体（003 转绿，页级 14/40；新增 f64 门禁用例） | next: work（slot 5／structure 3／style-call 1；`use` 归 D-1097-03）

### 2026-11-30 r18 · D-1097-03 交付进展（PLAN-1166）与页级口径

- PLAN-1166 已交付到"包入口可构建/可宿主"：`build_root_package`、回执 `entry/modules[]`、
  `acmod_package_lane` 3 例、宿主 `AcGuestEngine::load_package`＋`verify_units`、桥层
  `load_package_leaf`/`load` 的 AC 采用，套件 17/17。
- **页级 census 口径修正（重要）**：`load_app` 的 units 不是多数页面在产品路径上的 units
  （非路由页走 `load`/`load_source` 单单元内联；路由页才走 `load_app`）。用 `ui::ac_page_units`
  （`load_app` 链）逐页喂 `build_root_package`，40 页 2 成功；37 页在**共享 binder**（AV 同 units
  同失败，`List<..>` 不在该面）——**不构成 AC 缺口证据**；1 页 AC 专属
  （`acmod.state.unsupported-carrier: __age_ev_g_cities`，List model cell）。
- 因此 T-03 的下一步是**按产品装载入口**逐页复测（路由页 `load_app`、非路由页 `load`/`load_package`），
  以采用阶段错误（`ace.desktop.ac-module:` 前缀）为 AC 判据；AV 投影错误单列。已知 AC 首缺口：
  **List 类型 model cell 的根内载体**（`str`/record 之后第三类），与本计划 T-03 的载体普查同源。

### 2026-11-30 r19 · 页级 AC census 按产品入口（T-03 回填）

PLAN-1166 T-06（第三探）后的页级口径与结果（40 个页面入口，`AUTO_UI_ENGINE=ac`，`load`→失败回退 `load_app`）：

- **OK 8/40**；**AC 采用阶段失败 20**；AV 投影阶段失败 12（非 AC 缺口）。
- AC 20 条：14 条 `build_root_package` 的 **List bind** 拒（同页 AV 包编译成功 → AC 入口差异，待定位）；
  3 条 `Str` 载荷 handler 帧（AC 臂只收 i32 载荷）；1 条包路径 lowering 数值载体；1 条 loop 展开文本叶
  （既有 arm 边界）。
- 相对 r17 的 14/40（无包入口）而言：**8 页已在"产品装载入口 + AC 引擎"上真正跑通**（含原 002/001），
  20 页有具名 AC 首因，12 页停在 AV 投影（与 AC 无关）。
- 下一步（1097 T-03）：先定位 14 条 List bind（AC 包入口 vs AV 包编译的差异），再把 3 条 Str 载荷帧与
  1 条包 lowering 归类（扩帧/债务）；AV 投影 12 页按原 AV 车道归属登记。

### 2026-11-30 r20 · T-03 回填：List bind 真因已修，页级 AC 失败 20→12

PLAN-1166 T-06 定位：追加事件项的 span 是模块内偏移、合并程序按 flat 偏移定位，导致 `List` 表面检查
错位（假 List bind 失败）。修复（`93cfd7196`＋根车道集合注解）：45 项 span 平移＋派生项改写覆盖补齐＋
根车道 model 字段接受集合注解（AV 面不变）。产品入口页级 census：

- **OK 8/40**；**AC 阶段失败 12（原 20）**；AV 阶段 20（口径待复核）。
- AC 12 条：4 条裸 `[]` 字段、3 条 `Str` 载荷帧、1 条包路径数值 lowering、1 条 loop 展开、1 条
  `eval_expr` 改写缺口、1 条 List model cell 载体、1 条 native HTTP 边界。

### 2026-11-30 r21 · 页级 AC census 最终分类（T-03 回填）

产品入口口径 40 页：**OK 8 / AC 缺口 7 / List model field 边界 5 / AV 阶段 20**。

- AC 缺口 7：3 条带 `Str` 载荷的 handler 帧（AC 臂只收 i32 载荷词）、1 条包路径数值 lowering
  （`slot 0 type 0`）、1 条 loop 展开文本叶（既有 arm 边界）、1 条 `eval_expr` 改写缺口、1 条 native HTTP。
- List 边界 5：4 条裸 `[]` model 字段（无元素类型，store 推断不给 AC 采用点）＋1 条 `unsupported-carrier`
  `__age_ev_g_cities`——List cell 在根内无载体，属 PLAN-1165 载体边界；登记 D-1166-01，不扩门。
- AV 阶段 20：非 AC 缺口（页面在 AV 投影/装载阶段即拒），按原 AV 车道归属。

### 2026-11-30 r22 · T-03 回填：`eval_expr` 缺口关闭，下一缺口=包车道后置转换

- PLAN-1166 修复 `eval_expr`：入口模块**本地** `fn`（011-calculator）未进改写映射；现按 `bound.origins`
  的入口模块声明入映射（fn/type）。`no function named eval_expr` 消除。
- 产品入口 census：OK 8 / AC 12 / AV 20（数值不变，组成前移）；011 的下一条首错为
  `no local named self / numeric receiver has no method clone`——依赖包车道 bind 之后的组件后置转换
  （widget 属性、`self.*`/view-data 重写），AC 包入口尚未执行这些步骤。
- AC 缺口清单更新：3 条 `Str` 载荷帧（D-1166-02）、1 条包路径 lowering、1 条 loop 展开、**1 条后置转换**、
  1 条 native HTTP；List 边界 5（D-1166-01）。

### 2026-11-30 r23 · T-03 回填：后置转换纳入，011 `self` 残留

- 1166 的包事件编译已按 AV 顺序纳入 bind 后置步骤（widget 属性、record 字面量展开、文本/整型 graft）并为
  view lambda 体补 view-data 改写；夹具与固定组不变（core 3/3、package lane 3/3）。
- 页级 census 仍 **8 / 12 / 20**；011-calculator 的 `no local named self` 未消除，诊断落在入口源注释区，
  指向一个 span 归属不准的**合成项**。AC 缺口清单不变（实为 7 条，`self` 那条仍在）。

### 2026-11-30 r24 · T-03 回填：011 `self` 定位（computed view-data 文本叶）

- 落盘派生项定位：011 的 `self` 出现在文本叶 `__age_ev_text_0/3`，表达式 `self.pline.<…>`；`pline` 是
  **design/view 绑定**（`pline => pline_calc(...)`），既非 model 字段也不在 `view_data`（后者只承载列表字面量
  原文）。事件车道没有该绑定的物化面。
- 已加**具名边界拒** `source.age.view-data-leaf`（不再让解析器报 `no local named self`）；真实修复需要
  event 车道展开 design/view 绑定表达式（独立能力面）。
- 页级 census 仍 8/12/20；AC 缺口 7 条不变（其中 `self` 一条现为具名边界码）。

### 2026-11-30 r25 · T-03 回填：`Str` 载荷帧支持，页级 OK 11/40

- AC 引擎根模式 handler 帧现接受借用 `Str` 载荷（`(i64 ptr, i32 len)`），派发按回执帧编组；新门禁用例
  `ac_node_desktop_str_payload_crosses_the_handler_frame`；AC 套件 **18/18**。
- 产品入口页级 census：**OK 8→11 / AC 12→9 / AV 20**（3 条 `Str` 载荷页转绿）。
- 剩余 AC 9：4 裸 `[]` 边界（D-1166-01）、1 List cell 载体（D-1166-01）、1 包路径 lowering、1 loop 展开、
  1 computed view-data 叶（D-1166-03）、1 native HTTP。

### 2026-11-30 r26 · T-03 回填：003 包路径关闭（宽载体＋double 读回），页级 OK 12/40

- 1166 分支修完 003-converter 的三层卡点：宽载体只在 1097 分支（已 cherry-pick 对齐）、视图 lambda
  宽标量载荷帧（宿主扩为最多 3 个机器字，含单独 `i64`）、宿主状态读回按载体宽度定族（`double`/`f64`
  八字节 → `F64`，`float` → `F32`，四字节整数/`bool` 同前）。真实 003 经 `themes` 包车道装载后两实例读回
  `F64(0.0)`/`F64(32.0)`/`Str("Auto")`/`Bool(false)`；AC 套件 **19/19**。
- 产品入口页级 census（`census-page-1166-t.json`）：**OK 11→12 / AC 9→8 / AV 20**，40 输入不变。
- 剩余 AC 8 条全部为已具名边界，不再有"未知首错"：010 loop 展开文本叶（`acmod.call.rejected`）、
  011 computed view-data 叶（D-1166-03）、012 `__age_ev_g_cities`＋017/018/020/030 裸 `[]`
  （D-1166-01 List 模型载体，5 页）、032 `http.client` 原生面外。
- 1097 口径：`use` 包接线（D-1097-03）在 AC 入口不再是首错来源；这 8 条分别归 D-1166-01／D-1166-03／
  native HTTP 面，属 1166 之后的独立能力面。T-03 页级复验可按此收口，转 T-07 复审。

### 2026-11-30 r27 · T-03 回填：1166 复审通过（F-01 修复），页级 AC 首错全部具名

- PLAN-1166 T-07 复审 pass（`95e607148` / auto-ui `3d55aa50`）。复审中发现并修复 F-01：013-todo 在 AC
  派生期 panic（字段门用集合注解放行列表 cell、seed 用另一判据当列表 ⇒ `field_type` 期望panic）；修法为
  两判据同判＋seed 具名拒＋改写映射唯一类型兜底。013 首错变为
  `unsupported-carrier: __age_ev_g_st_todos`（D-1166-01）。
- 产品入口页级 census（`census-page-1166-z.json`）：**OK 12 / AC 16 / AV 12**。与 r26 的 12/8/20 相比，
  8 页从 AV 投影（`widget compile thread panicked`，环境性、两次运行间摆动）推进到 AC 阶段；
  AC 阶段 16 条首错全部具名：010 loop 展开文本叶、011/024 computed view-data 叶（D-1166-03）、
  012/013/017/018/020/030 List 载体（D-1166-01）、025/026/027/038/041 注入私有隐藏记录类型
  （D-1166-05）与 stdlib 文本方法未链接（D-1166-06）、029 视图数据 owned 元素（D-1166-07）、
  032 `http.client` 原生面外。
- 对 1097 的口径：`use` 包接线（D-1097-03）已不再是任何页面的首错来源；剩余 AC 缺口分属
  List 载体、view-data 物化、注入类型可见性、文本链接四个独立能力面，1097 的 W2 页级验收据此
  可把"AC 入口不可达"从 W2 缺口清单移出，改为按能力面跟踪。

### 2026-11-30 r28 · 收据：PLAN-1166 两仓落主，D-1097-03 关闭

- auto-lang master **`23f58a967`**（8 文件 +2753/−395）、auto-ui master **`acbd90a0`**（5 文件 +605/−55）；
  规范沉淀 `c64f9c72d`（新 `docs/specs/auto-ac/component-package-wiring.md`＋
  `component-loadable-module.md` §4/§9 更新）。PLAN-1166 已归档。
- 合并后主检出门禁：ace-source 1193/1195（2 红＝既有基面）、ace-native 335/358（22 sched
  D-1129-06＋1 console D-1142-05）、ace-runtime PASS；AC 宿主套件 19/19；产品入口页级 census
  12/16/12（16 条 AC 首错全具名：D-1166-01/03/05/06/07、native HTTP）。
- **D-1097-03 关闭**：`use` 包导入不再是任何页面的首错来源；组件道的包接线、`Str` 载荷帧与
  宽载体（`f64`/`double`）宿主读回均已交付。1097 剩余页级缺口不再含"AC 入口不可达"，
  转由上述具名能力面承受（List 载体、view-data 物化、注入类型可见性、文本链接）。
- 1097 的 W2 口径据此更新：T-03 页级复验以本 census 为基线；V-AC-WAVE2 用
  `ui::ac_page_units`（1166 交付的公共解析入口）可直接按页面源产出 units，无需 AV 投影。

### 2026-11-30 r29 · T-03 回填：V-AC-WAVE2 全量页级 oracle 基线（107 输入：70 通／37 具名）

- **oracle 口径**：T-01 的 107 输入清单（`plan-artifacts/plan-1097/t01-probe/results.tsv`：70 widgets
  页＋37 ui 示例）。app 入口（`ui/*`）按产品链 `ui::ac_page_units` 解析 units 后
  `AcGuestEngine::load_package` 构建；`widgets/*` 是独立路由页，按单源根车道
  `AcGuestEngine::load` 构建（不与 `pages/` 兄弟单元一起判）。成功判据＝构建＋装载＋`init`＋
  state/text 读回全部成立；报告记录每个输入的阶段、首个具名错误与读回事实
  （`wave2-baseline-05.json`；runner 源码 `plan-artifacts/plan-1097/wave2_oracle.rs`，不入库）。
- **结果**：**107 输入 70 通、37 具名失败**（65 widgets 页＋5 ui 页；失败全部有码，无 panic、
  无未知首错）。通项读回示例：001 `theme_name=str:Auto; dark_mode=bool:false; texts=1`、
  004 三个 str 字段、010 7 字段含 bool/str、ace-node-counter `count=int:0; texts=1`。
- **失败分类（37）**：
  | 类 | 页数 | 示例/码 |
  |---|---|---|
  | pac 依赖包单元未进 units（`use back.api` / `components.<mod>`） | 11 | 015/019/021/022/023/025/029/031-image（`unknown module back.api`）；027/038/041（`no record type named FileManagerRow/BoardRow/TabsRow`） |
  | `List` 模型字段无载体（D-1166-01） | 2 | 012 `__age_ev_g_cities`、013 `__age_ev_g_st_todos` |
  | `component-mir global.type`（"global read into a slot of another type"） | 2 | 014-weather、024-charts（新类，见 D-1097-07） |
  | 视图绑定不可在事件面执行（`widget-view-unsupported`） | 2 | 003-converter、005-login |
  | `print` 前导函数不在包程序（`no function named print`） | 3 | 006/008/009 |
  | 部件视图/结构面（`style-call`、`component-unsupported` 三页、`source.syntax` widget-in-module、`handler-outbound`、`view-escape`、`stdlib text not linked`、`source.unsupported` 返回注解、`source.lex` 反引号） | 12 | 007/016/017/018/020/026/028/030/031-paint/002 等 |
  | 单源车道：`http.client`、重复 handler、`[ ]` 视图数据 token、文本叶非整数 | 5 | 032、code-editor、filetree/treeview/flow-diagram、menubar |
- **多页 `pages{}` 前提更正**：027/029/031-image/031-paint/041 **都不声明 `pages{}` 或 `routes{}`**
  （逐文件核对）；它们在 T-01 时代的 `source.age.slot` 症状是 `use` 前门的表现，1166 后已消失。
  这五页当前首错分别是 pac 依赖包单元（025/029/031-image）、导入记录可见性（027/041）、
  stdlib 文本链接（031-paint），**不存在"多页组件选择"缺口**。组件选择本身已由 1166 的
  "入口模块声明组件即入口"覆盖；多页应用的真实面是 widgets-gallery 的 `routes{}`（70 路由页
  在该 app 内共享一个包）。
- **附带修复（1097 分支 `200105eb0`，待合入）**：包事件派生此前不把组件的合成记录
  （`__age_p_hidden_record_*` 等记录列表元素型）带进合并程序；现在随派生项一起追加 TypeItem。
  025/026/027/038/041 的 `no record type named __age_p_hidden_record_App_0` 全部消失，首错前移到
  上表的 pac 依赖/视图类（六页 subsets 实测，`wave2-subset-05.json`）。
- **下一步**：①pac 依赖包单元进 units（D-1097-06，11 页，最大共用面）；②`component-mir global.type`
  （D-1097-07，2 页）；③其余视图/结构类按页归属；④`routes{}` 多页宿主（gallery 70 页同包）作为
  WAVE2 的路由车道切片。

### 2026-11-30 r30 · T-03 续：后端合同进入页单元（`back.api` 8 页首错前移），嵌套 `components/**` 归部件包面

- **改动（1097 分支 `ace_route.rs`，auto-ui）**：`ui::ac_page_units` 在页单元解析后调用
  `ace_back_api::append_contract(app, …, Scoped)`——与产品 `load_front_package` 同一条链，
  页的 `use back.api` 合同单元随 units 一起进入包绑定。
- **效果（`wave2-baseline-07.json`，107 输入）**：总体仍 **70 通 / 37 具名失败**（8 页是首错前移，
  不是新通项）；`unknown module back.api` **从 8 页降为 0**。8 页各自前移到不同的具名类：
  015 → `back::api:61 constructor None needs an expected type`；019 → `handler-navigation`
  （路由导航需 checked widget host）；025 → `app::fmt stdlib text method not linked`（D-1166-06）；
  029 → `move-required`（D-1166-07）；031-image → `clone` on `future`；021/022/023 同族。
  失败类分布：`no record type named` 5、`component-unsupported` 5、`no function named print` 3、
  `widget-view-unsupported` 2、`unsupported-carrier` 2、`component-mir` 2，其余 16 单页类。
- **嵌套 `components/**` 实验（已回退，不入库）**：把 `front/components/*.at` 直接作为
  `app::components.<stem>` 单元加入会在 `components/file_icon.at`、`components/package.at` 上
  报 `expected fn, found widget/name`——这些文件是部件/元数据，不是普通模块单元；正确路径是
  部件包准备（`append_widget_packages` 的候选/包声明链），不是扩模块清单。027/038/041 的
  `no record type named FileManagerRow/BoardRow/TabsRow` 因此仍归 D-1097-06 的 components 半边。
- **验证（1097 分支，未合入）**：ace-core 包派生 3 例全过；auto-ui AC 宿主套件 **19/19**。
- **下一步**：components 半边走部件包链（D-1097-06）；`back::api` 生成单元的 `None` 标注（015）；
  `component-mir global.type`（014/024，D-1097-07）；`handler-navigation` 的路由宿主能力（019）。

### 2026-11-30 r31 · T-03 续：D-1097-07 关闭（合成记录单一标称身份），014/024 前移到 `List` 载体

- **根因**：记录列表视图数据（`var hourly = [ {…} ]` / `var seed = [ {…} ]`）在组件投影期合成记录
  `__age_p_hidden_record_App_0`；包绑定器把**声明** mangle 成 `t3_appm3_app___age_p_hidden_record_App_0`，
  而部件属性投影与派生项仍用**源名**引用它。派生 store 的 cell 类型是 `List<裸名>`，而注入侧槽位是
  `List<mangled>`——两个不等价 nominal 类型，MIR 校验报 `global.type`（读另一类型槽位）。
  （此前的 `200105eb0` 追加裸声明只是让"裸名"有定义，未消除两种身份。）
- **修法（`470f36fd4`）**：在包事件编译里建立"合成记录裸名 → 绑定器符号"映射（按入口模块
  `type_symbol` 与已声明类型名求交），①把映射并入派生项改写；②对**合并程序整体**做同名归一
  （类型注解、表达式构造名 `CtorNamed`、record 字面量），在派生项并入与绑定后转换之后各跑一次；
  ③丢弃被映射掉的裸声明，避免第二身份残留。另把 `global.type` 诊断从一句话扩为"槽位类型 / global 名 /
  global 类型"，便于按类型定位。
- **效果（`wave2-baseline-19.json`，107 输入）**：总体 **70 通 / 37 具名失败**不变，**通项集合逐一相同
  （无回归）**；`component-mir global.type` **2 → 0**，014-weather 与 024-charts 前移到
  `acmod.state.unsupported-carrier`（`__age_ev_g_hourly` / `__age_ev_g_seed`，即 D-1166-01 的
  `List` 载体边界）。失败类分布：`component-unsupported` 5、`unsupported-carrier` 4（012/013/014/024）、
  `no type named` 4、`no function named print` 3、`no record type named` 3，其余 18 单页类。
- **验证**：ace-core 包派生 3/3；`age_package` 8 过 + 1 既有基面红（`age_package_legacy_list_default_types`）；
  av-core `mir_verify` 18/18；auto-ui AC 宿主套件 **19/19**。
- **下一步**：`List` 状态载体（D-1166-01）现为最大共用面（4 页）；`component-unsupported` 5 页
  （含裸 `[]`/组件字形）、`no type named` 4 页、`print` 前导 3 页。

### 2026-11-30 r32 · T-03 续：`List` 状态载体取号 PLAN-1167（L2 设计 66）；四页共用面转独立计划

- **实测定性**（源码级）：012 `cities` 仅视图遍历；024 `seed` 仅视图遍历；013 `st_todos` 页面源码
  不直接引用（部件属性注入）；014 `hourly`/`daily` 视图遍历＋handler 内 `= [ … ]` 整体重写。
  元素均为 record 且含 `str` 叶。⇒ 只读物化不能覆盖 014，"是否只读"也不宜作跨模块判据。
- **为何不塞进 1097**：根车道承载 `List` 需要状态根布局（handle cell）、跨域所有权与 epoch 释放、
  回执/宿主逐元素读回协议——属 `ac.state/1` 的 ABI 扩展（L2）。按流程先设计后实施：
  - 设计 **Design 66** `docs/design/66-ac-list-state-carrier.md`（handle cell、epoch 释放、
    长度/元素帧、`elements` 回执键、失败语义、切片与风险），已登记 `docs/design/00-intro.md`；
  - 实施计划 **PLAN-1167**（T-01 布局/lowering → T-02 回执/宿主读回 → T-03 写回与释放 →
    T-04 负控/WAVE2 → T-05 复核合入），验收 AC-01..05 与 V-1167-*。
- **1097 口径**：012/013/014/024 在 WAVE2 的"通项"依赖 PLAN-1167 AC-05；1097 T-03 的页级验收
  在这四页上记"待 1167"，不重复计入本计划的实施面。其余 33 条具名失败照旧按能力面跟踪。

### 2026-11-30 r33 · T-03 回填：AC-HOST 存储交付，012 首错前移到 list-place 链

- PLAN-1167 T-03 交付 AC-HOST 存储最小切片（`e771434ed`）：AGE 文本记录描述符补 `eval`/`unit`、
  collections 运行时加模块内存储表、stateful 车道收 `storage.get/set`、storage 模块链集合运行时。
  门禁：`acmod_storage_host` 2/2，其余 acmod 套件 6/13/3/5 全绿，core 包派生 3/3。
- **012-clock 复测**：存储调用不再是首错；本轮首错为 `slot 657 type 6 (Some(Place(List)))`，
  与 024-charts 同一 **list-place 链**。013 仍为 `List<Dyn>`、014 为 Dyn 槽位。
- 1097 页级台账：012 状态由"AC-HOST 存储"更新为"list-place 链"，四页的共用阻塞收敛到
  list-place lowering + Dyn 列表/槽位两个能力面；WAVE2 全量数字待这两刀后重跑。

### 2026-11-30 r34 · T-03 回填：D-1167-01 写后读关闭，012/024 首错保持

- 1167 `2995a388f`：place 写回形状的列表自写不再 drop 节点（同 bits 跳过 drop）、列表写 MOVE 清零源、
  列表读借用；`acmod_list_cell_lane` 8/8（同调用/跨调用写后读）。D-1167-01 关闭。
- 012/024 oracle 复跑：首错不变——012 `object/dynamic slot type 7`（Dyn）、024
  `record list elements need the host value model`（T-02b）。WAVE2 仍 70/107。

### 2026-11-30 r35 · T-03 回填：Dyn/Clone/时钟落地，三页首错前移

- 1167 `cb92290a8e`：Dyn 槽位、`DynPack/DynIs/DynTake`、`List<Dyn>` 布局、List/Dyn/Place 的 Clone、
  widget-host 时钟。acmod 套件 8/6/2/13/3 全绿；D-1167-01 已在前一收据关闭。
- 三页实测：012 `slot 680 is not an aggregate`（DynTake dst 需 scratch Cell 回填）、013 未覆盖的
  list/variant 指令、014 Object 面。WAVE2 仍 70/107；逐指令移植呈长尾，建议下一刀改为把含集合指令的
  单元委派给集合车道 lowering。

### 2026-11-30 r36 · T-03 回填：Dyn 正确性修正，012 首错前移到文本扫描族

- 1167 `b83b1d8d3`：`DynPack` 以元素 Cell 打包类型化源、`DynTake` 经 scratch Cell 落回类型化 dst、
  list/Dyn 槽位纳入退出清扫、list/Dyn 作元素时共享引用。acmod 套件 8/6/2/13/3 全绿。
- 页级实测：012 `av.text.scan/1`（文本扫描族，未覆盖）、013 `St_ToggleTodo` 的 list/variant 指令、
  014 Object 面、024 record 元素宿主值型。
- 架构结论（Design 66 §6b）：委派集合车道需改 ABI/宿主读回契约，不在 1167 切换；WAVE2 仍 70/107。

### 2026-11-30 r37 · T-03 回填：list_field_get 落地；013 转出（list_field_view 属跨车道缺口）

- 1167 `16e4baae91`：`ListFieldGet` 落地（peek + path 逐段 field_get + 形状回填）；集合指令拒绝统一
  点名（`list_field_get`/`list_field_view`/…）。acmod 套件 8/6/2/13/3 全绿。
- 013-todo 新首错 `list_field_view`：**collections 车道也没有该指令的 lowering**（仅 av-core 解释器/ABC
  与 verify 有）——是 native 两车道共同的前端/desugar 缺口，不属状态根车道遗漏；013 转出 1167 的
  增量队列，登记为跨车道待办。WAVE2 仍 70/107。

### 2026-11-30 r38 · T-03 回填：Object 面落地，014 首错进到代码生成体量

- 1167 `ad521730a5`：`Object{elem}` 槽位、`ObjectNew/ObjectGet/ObjectSet`、Object 列表元素（共享引用）
  全部落地；acmod 套件 8/6/2/13/3 全绿。
- 014-weather 复测：集合/对象 lowering 全过，首错变为
  `Compilation(CodeTooLarge)`（`weather_data_hourly_for`）——生成函数体量超限的新类，登记 D-1167-03。
- 012/013/024 首错不变（`av.text.scan/1` / `list_field_view`（D-1167-02）/ record 元素 T-02b）。
  WAVE2 仍 70/107。

### 2026-11-30 r39 · T-03 回填：D-1167-03 量测完成（MIR 1327/19，超限来自展开系数）

- `dd99a20dba`：`ACE_DUMP_MIR` 钩子前移到 verify/emit 之前（沙箱只透传 `ACE_*`，原名不可见）。
  实测 `weather_data_hourly_for` = 1327 条 MIR / 19 块（`daily_for` 897），MIR 体量正常；
  `CodeTooLarge` 来自本车道集合操作的代码展开系数（元素 Cell、分支块、scratch 槽、逐槽退出清扫）。
- 下一页动作：降展开系数（共享 scratch、合并 def_element 分支、把退出清扫收敛到函数级一次），
  而非拆分函数。WAVE2 仍 70/107。

### 2026-11-30 r40 · D-1167-03 关闭：014 越过代码生成，首错前移到 record 元素宿主值型

- 1167 `3a97091448`：失败清扫改为**每函数一次**（guard 带状态字直跳失败块），元素回读帧按
  **模块 global 序号**导出/记账（原用 program 字段序号，导致 014 链接期
  `undefined symbol: acmod.list.21.elem.v1`），`ACE_DUMP_MIR` 增打 CLIF 体量。
- 量测：`weather_data_hourly_for` 修复前 **values 1,075,598 / insts 3,540,212 / blocks 5,018**
  （regalloc2 2M 虚拟寄存器上限 → `CodeTooLarge`），修复后 **26,998 / 40,513 / 2,519**（定义成功）。
- 门禁：ace-native 固定组 **359/382**；23 个失败与基线逐项一致（22 `sched_m2_1067` 缺
  `mn_pio_*` 链接符号 + 1 platform-io 审计）——已在基线提交复现，归环境/工具链；状态根套件
  8/6/2/13 全绿。
- **014 首错前移**：`state cell 'hourly' has 'record' elements; the host value model carries
  scalar/str list elements only` —— 即 T-02b（record 元素宿主值型），具名拒绝而非超限。
  WAVE2 仍 70/107（本次只改可构建性，未改页通项计数）。

### 2026-11-30 r41 · T-02b 落地：014 通项；fmod 关闭；024 转 Tick 投递

- 1167 `87a1d998d4` + auto-ui `c70d2cad`（T-02b）：record 列表元素按字段读回
  （回执 `elements.fields` 发布 name/kind/type/width/offset；元素帧给镜像 + `str` 块；
  宿主 `AceStateValue::Record`），**014-weather 全项通过**（`hourly=list:8`、`daily=list:5`）。
  套件：`acmod_list_cell_lane` 9/9、ace-native 固定组 360/383（23 个失败与基线一致）、
  auto-ui AC 套件单线程 20/20（record 断言翻转为读回）。
- 1167 `61f58f2b9c`（D-1167-04）：text-runtime 定义 `fmod`/`fmodf`（精确整数长除法），
  **024-charts 构建并装载成功**；首错前移到 `Tick` 投递（D-1167-05：AC 车道无 Tick 泵）。
- auto-ui `b46a5f10`（D-1167-05）：AC 车道接入宿主 Tick 泵（`tick_interval_ms`/`live_identities`
  共用 AV 规则，`Tick` 走 `acmod.call`），装载期拒绝删除；**024-charts 全项通过**
  （`seed=list:6`、`monthly=list:6`）。AC 套件单线程 20/20。
- 1167 `e1a4fcbee0`（D-1167-06）：文本扫描族在状态根车道落地（`ac_rt_trim_range` /
  `ac_rt_str_find`；trim 落 owned 文本或标量计数，find 与解释器同标量索引）；**012-clock 全项通过**。
- 1167 `1a8f37b3c2`（D-1167-02）+ auto-ui `2c1aca54`（D-1167-07）：`ListFieldView` 零拷贝借用视图
  落地；AC 载荷帧扩到 7 字。013-todo **构建通过**、7 参 handler 被接纳，余下首错为
  `st_todos` 元素退化为 `dyn`（D-1167-08，包派生面）。
- 1167 `34d95567d8`（D-1167-08）：包 store 记录列表保留元素身份（动态列表规则只对无注解列表生效 +
  `CallGlobalSet` 携带声明类型）；**013-todo 全项通过**（根 cell `[]Todo`）。`ea1e22610d`：文本叶
  显示 `str`/`bool`；**widgets/menubar 全项通过**。
- **WAVE2（1167 分支实测，六轮四块并行 + 去重，107 输入）**：**71/107**（本轮起点 66/107；
  012、013、014、024、menubar 转 ok，无回归）。四页 W2 目标（012/013/014/024）**全部通项**；
  余下 36 个失败里 34 页是包/模块门（1097 包派生面），1 页 `http.client/1`，1 页包面文本诊断。

### 2026-11-30 r42 · PLAN-1167 已复核并合入两仓：W2 四页通项

- 1167 复核记录：AC-01/02/04/05 通过，AC-03 的"释放恰一次"按 **D-1167-09** 记录（回滚复原已用
  新用例覆盖，`acmod_list_cell_lane` 11/11）；健康检查通过（本轮改动文件 rustfmt 干净、无游离
  调试输出、无新警告）。规范沉淀：重写 `docs/specs/auto-ac/native-instance-state.md`
  §2/§3/新增 §3a/§7/§8。
- 合入：auto-lang `1948b981c4`（merge plan-1167-dev），auto-ui `a357ff57`（同）。计划归档
  `docs/plans/archive/1167-ac-list-state-carrier.md`（status: archived）。D-1166-01 载体部分关闭、
  4 页裸 `[]` 余项转包派生（元素类型推断）。
- **对 1097 的直接影响**：T-03 的车道面（List/Dyn/Object/place/存储/文本扫描/元素视图/载荷帧/
  Tick/文本叶显示）全部落主；WAVE2 四页通项，1097 待办只剩包/模块门 34 页（包派生面，含 4 个
  图表 widget 的 `alertdialog: unknown function toast`）、1 页 `http.client/1` 与真窗帧
  （V-AC-DESKTOP）。PLAN-1097 的 T-03 全量收尾与 T-04/T-09 仍 OPEN。
- **合入后门禁（master 实测）**：`cargo t ace-native` **364/387**（23 个失败与基线一致）；
  auto-ui `ace_node_desktop_ac` **单线程 20/20**。**更正**：4 个图表 widget 的失败在两分支与 1097 worktree 上
  完全相同（`app::alertdialog: unknown function toast`），此前「本分支缺 1097 核心提交」的
  归因不成立（两分支都含 `200105eb04`/`470f36fd47`）；09:18 的 70/107 不可复现，以合入后新测为准。
  与 1097 分支 70/107 的差恰是 4 个图表 widget（`app::alertdialog: unknown function toast`），
  已在 `dd99a20dba` 复现——本分支缺 1097 的包派生核心提交（`200105eb04`/`470f36fd47`），
  合入时随 1097 同步。余下 40 个失败中 16 页属包/模块门（1097 面），本车道面剩 012/013/024。

### 2026-11-30 r43 · T-03 收尾立项：AC 包派生面作为 T-03b（不另开计划）

- **用户裁定**：剩余工作全部是 AC 包派生面，在 PLAN-1097 内**加 phase**（T-03b），不新建计划。
  1167 车道已收（List/Dyn/Object/存储/文本扫描/元素视图/载荷帧/Tick 落主），不在此面继续推。
- **当前分母**：36 失败 = **34 页前门/包派生（T-03b）** + 1 页 `http.client/1`（原生面外，具名排除）
  + 1 页包面文本诊断；真窗帧归 T-03/T-04。
- **本轮实核**（master 后树 + transient WAVE2 oracle）：
  - `widgets/alertdialog` 单源路径 **ok**；`widgets/area-chart` 同树失败
    `bind source.module-symbol: module app::alertdialog: unknown function toast`。
    ⇒ 图表四页的失败是**包单元整收兄弟页**的串扰，不是图表页自身或 1167 车道缺口。
  - `front_route_modules`（auto-ui `ace_route.rs:15-52`）把 `front/pages/**` 全量收进 units；
    `derive_component_event_items_for_package`（auto-lang `age_component.rs:9541`）的
    `bind_packages_age_mode` 绑定**全部** units，任一单元失败即整包失败。
  - `append_widget_packages`（auto-ui `ace_widget_packages.rs:349-413`）只处理
    `node.package_imports`（`use { package: … }`），不处理 `use components.<mod>`；
    018/027/038/041 因此仍以模块/记录缺失失败。
  - oracle 环境：013-todo 需 `ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`
    （`collections-runtime-inprocess` 工具，`target-runtime-ip/runtime-release`），
    否则 `mn.infra: a list-cell module needs the collections runtime lib`——runner 环境问题，
    不是代码回归。
- **工作项**（已写入 §8 T-03b）：P-01 页级单元闭包（4 图表页不再含 `app::alertdialog`；
  gallery `routes{}` 按显式路由集合保留）；P-02 `use components.<mod>` 走部件包链；
  P-03 裸 `[]` model 字段元素类型推断；P-04 `print`/`toast` 前导函数具名处置与其余按页边界。
- **下一步**：T-03b P-01 先落地，复跑 107 输入并重基线。

### 2026-11-30 r44 · T-03b P-01/P-02 落地：census 71→76/107，四图表 widget 转绿

- **P-01 页级单元闭包（auto-ui `ace_route.rs`，已实现）**：新增 `ac_page_modules`——入口页只收
  `use`/`app.<mod>` 可达的 `app::*` 模块；有 `routes {}` 的多页 app 仍收全部页（显式页集）。
  `ac_page_units` 改用它。`widgets/{area,bar,donut,line}-chart` 不再绑定无关兄弟页
  `app::alertdialog`，四页全部转绿并读回 record 列表（如 `monthly=list:[record:{desktop:int:186,...}]`）。
- **P-02 兄弟部件包（已实现，净零但前移 027）**：新增 `ac_page_component_modules`，把
  `use components.<mod>` 解析为同项目的 `components` 包单元（`PackageModuleInput{package:"components"}`），
  组件内部的裸 `use x` 在该包内解析。027 首错从 `no function named fm_path_index`
  前移到 `module components::native_directory: unknown module auto`（`use auto.fs/file/image/path`
  原生 provider）；018/038/041 不变。
- **全量 census（master 后树 + 上述改动，107 输入）**：**76 通 / 31 失败**（P-01 前 71/36；
  无回归，P-02 前后同为 76）。失败 31 按首错分类：components/native provider 1（027）、
  store 合成记录身份 2（038 `BoardRow`/041 `TabsRow`：store 注入类型已在 `app` 单元，但包绑定仍报
  `no type named`，疑 D-1097-07 同族的第二身份）、裸 `[]`/record model 字段 5（017/020/021/023/030）、
  `print` 前导 3（006/008/009）、路由/视图/widget 面 6（018 路由页 widget、019 routing host、
  028 handler-outbound、002 lex 反引号、022 future、code-editor duplicate handler）、
  003/005 widget-view、007 style-call、011 `self`、015 `None` 标注、016 返回注解、025/031-paint
  stdlib 文本、026 view-escape、029 move-required、031-image future.clone、treeview `toggle_id`、
  filetree `mir.clone-type`、032 `http.client/1`（原生面外）。
- **环境（重要）**：`ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB` 必须是 **in-process** 构建
  （`experimental/ace/target-runtime-ip/runtime-release`，feature `in-process`）；误用普通
  runtime-release 会得到 `acmod.module.forbidden-import: ExitProcess`（模块把进程退出带进 in-process 宿主）。
- **测试证据**：`ace_route::tests` **6/6**（新增：页闭包含 helper 不含无关兄弟页；`routes{}` 保留
  全页集；`use components.x` 以 `components` 包单元进入）；auto-ui `ace_node_desktop_ac`
  **20/20**（单线程，`ACE_NODE_DESKTOP_PREPARED_RUSTC` 已准备；未准备时 14 红是
  `PREPARATION_REQUIRED`，非代码失败）。基线文件 `plan-artifacts/plan-1097/wave2-p01-107.json`、
  `wave2-p02-107.json`、`ac-host-p01p02b.log`。
- **下一步**：P-03 裸 `[]`/record model 字段与 038/041 store 类型身份；P-04 `print`；再逐页清剩余
  具名面。改动在 `D:/autostack/.wt/lang-1097/auto-ui`（分支 `plan-1097-dev`，未提交）。

### 2026-11-30 r45 · T-03b P-03：store 记录身份与类型支撑落地；裸 `[]` 只剩具名边界

- **提交**：auto-ui `885b4905`（P-01/P-02）、`29e07fac`（front 支撑模块）；auto-lang `d3da3ace2a`
  （P-03 记录符号映射）。三笔分别在两仓 `plan-1097-dev`，master 只含计划簿记。
- **P-03 store 记录身份**（auto-lang `age_package.rs`）：派生 cell 在绑定之后追加，其源码名
  （`List<Record>.new()` 占位与 handler 里的 `Record { … }`）需映射到绑定器符号；映射只取**入口模块**
  自己的 `type_origins`（store 投影已把记录注入入口），跨模块名仍走 import 映射；`rewrite_expr`
  补齐 `MethodCall`/`Field`/`PySlice`/`GenericType` 的遍历。单测
  `a_derived_record_list_cell_names_the_bound_record_symbol` 固化形状；`package_event_program` 2/2。
  **038/041 越过 `no type named BoardRow/TabsRow`**：038 首错前移到
  `av.collections/1 list_remove outside the mn surface`（1167 车道指令缺口），041 前移到
  `no function named toggle_id`（部件函数导入）。
- **P-01 补丁：front 支撑模块**（auto-ui `ace_route.rs`）：`types.at`/`*_store.at` 等只被按名引用、
  没有 `use` 行；017 的 `Message` 声明在 `types.at` 而 `chat_store.at` 直接用，闭包过滤把它丢掉了。
  现在保留项目 `front/*.at` 直属支撑（排除 shell `app.at`），只过滤未引用的兄弟**页**。017 因此越过
  `unknown type Message`，首错前移到裸 `[]` model 字段门（`st_contacts`）。`ace_route::tests` **7/7**。
- **裸 `[]` 结论（D-1097-08）**：017 `contacts`、020/030 `playlist` 都是 `var x = []`，只有
  `Http.get_json`/`data.entries` 赋值，**没有唯一元素类型**可推（现有推断只覆盖字面量/push 点）。
  按用户"无法唯一推断时保留具名诊断"的裁定不做 dyn 兜底；三页记为具名边界，待 usage-derived 形状或
  动态列表载体。
- **全量 census**：107 输入 **76 通 / 31 失败**（`wave2-p03b-107.json`，与 P-01/P-02 持平，无回归；
  失败组成前移：038/041/017 换首错，四图表页仍绿）。auto-ui `ace_node_desktop_ac` **20/20**。
- **下一步**：P-04 `print`/`toast` 的原例可观察行为核对；038 `list_remove` 与 041 `toggle_id` 的
  最小复现归能力面；真窗收据与 T-04/T-09。

### 2026-11-30 r46 · T-03b P-04：`print`/`toast` 按“不适用”合同缺席，WAVE2 79/107

- **合同依据**：W1 台账明记 006/008/009 的 `print` 交互格归 A2Vue、AV 行记「不适用」；
  `m2-autoui` D-④-4 记载 foreign handler（`print` 等）在 AV/Vue 均具名缺席/零效果。AC 事件车道
  据此把 `print`/`toast` handler 记为 **absent**（不铸入口，派发按消息名拒绝），而不是铸一个绑定未知
  函数的入口。
- **实现**（auto-lang `age_component.rs`，提交 `837fae840d`）：新增 `has_foreign_effect_builtin`
  （只认具名效果 `print`/`toast`，走 `Effect`/`Call` 两种投影）；`derive_event_items` 在载荷检查前把
  这类 handler 记入 `absent_handlers` 并跳过。**不收窄为“所有 Effect 裸调用”**——effect 位的
  free call 仍是受检调用（核心测试
  `age_package_distinguishes_message_sends_from_checked_free_calls` 守住），其他域外体仍走
  `body_foreign`。
- **结果**：**006-hero-section、008-pricing-table、009-article-feed 三页构建/装载/读回通过**；
  WAVE2 **76 → 79/107**，恰好三处变化、无回归（`wave2-p04b-107.json`）。
- **回归**：`ace-core --lib` **124 过 / 2 红 / 1 ignore**；两红
  （`packages_reject_private_access_const_assign_store_export_and_templates`、
  `age_package_legacy_list_default_types_match_their_elements`）在干净 master stash 上同样红，
  属基线既有，不归本改动。auto-ui `ace_node_desktop_ac` **20/20**。
- **剩余 28 页**：裸 `[]`/record model 字段 5（017/020/021/023/030，D-1097-08）；部件/模块 5
  （018 路由页按 fn 导入、027 `auto.*` provider、041 `toggle_id`、treeview/filetree `mir.clone-type`、
  code-editor 重复 handler）；视图/语言面 17（003/005、007、011、015、016、019、022、025/031-paint、
  026、028、029、031-image、002 lex、032 `http.client/1` 原生面外）；038 `list_remove` 车道。
- **下一步**：按用户裁定为 027 `auto.*`、019 路由宿主、stdlib/future 类做最小复现，确认能否经正确装配
  接入；否则交对应能力计划。1097 继续持有原页复验与 W2 签发；真窗收据与 T-04/T-09。

### 2026-11-30 r47 · V-AC-WAVE2 真窗：`widgets/alertdialog` 由 AC 机器码渲染

- **收据**：`plan-artifacts/plan-1097/window-alertdialog.json`——`engine=ac`、
  `frames_rendered=34`、`errors=[]`、`machine_dispatches=0`（未给输入脚本）、
  `module_sha256=be3cfa018f05…dceb`，状态字段 `activeTab`/`show`/`__toast`。
  入口：`ace_node_desktop_window --source auto-os/widgets-gallery/src/front/pages/alertdialog.at`
  （`AUTO_UI_ENGINE=ac`，`ACE_NODE_DESKTOP_PREPARED_RUSTC` 已准备）。
- **限制**：同一 harness 的 `--project 014-weather/src/front/app.at` 在 AC 采用前被
  `widget compile thread panicked` 拦下（AV 投影线程；与 r27 记录的环境性摆动同型）。
  项目链真窗需单独定位该 panic，不能据此判 AC 页失败；单源 widget 页真窗已成立。
- 真窗覆盖仍以逐页/代表页推进；76→79 的页级结果不冒充真窗通过。

### 2026-11-30 r48 · 最小复现与归口：装配缺口已补，027/019/future 归能力面

- **装配平权提交**（auto-lang `b3223ac258`）：AC 事件程序改与 AV 包车道同口径——
  ①`.split(…)` 不再硬编码为未链接（`split=true`）；②派生体可能来自被投影的 store 单元，
  import 映射改用**全部绑定单元的并集**；③`import_symbol_map` 补多段包模块
  （`bps.navigation.filetree.tree_util`）；④传入 legacy widget 与数值提升跨度
  （被内联进 widget 的 store 体允许 int↔float 提升）。WAVE2 仍 **79/107**、无回归；
  `ace-core` 124 过（2 红为 master 既有）；`ace_node_desktop_ac` 20/20。
- **前移**（未转绿）：025 越过 `name_key`/数值提升到 `native f32 text display is unsupported`；
  041 越过 `toggle_id`/参数提升到 verify 参数面（f32 形参 vs i32 实参）；031-paint 越过 `split`
  到 `view-escape`（owned 元素视图）。
- **最小复现结论与归口**：

  | 面 | 页 | 复现事实 | 归口 |
  |---|---|---|---|
  | `auto.*` 宿主原生 | 027 | `components::native_directory: unknown module auto`；`stdlib/auto/{fs,file,image,path}.at` 是 `#[vm]` 宿主函数，AC 宿主无对应 action | **能力面**：AC 宿主原生 provider（D-1097-09） |
  | router navigation | 019 | `source.age.handler-navigation`；`ace_ac_guest` 无导航入口/路由宿主协议 | **能力面**：AutoUI 路由宿主协议（D-1097-10） |
  | future/scheduler | 022、031-image | `expected list, found future`、`future.clone` | **能力面**：A2R/调度车道（D-1097-11） |
  | 裸 `[]` 宿主 JSON | 017/020/030 | 只有 `Http.get_json`/`data.entries` 赋值，无唯一元素类型 | **T-03b 债务** D-1097-08（usage-derived 形状） |
  | `list_remove` | 038 | `av.collections/1` 指令在 mn 面外 | **1167 collections 车道**扩展 |
  | f32 文本显示 | 025 | `native f32 text display is unsupported` | lowering 文本显示面 |
  | 参数数值提升 | 041 | verify：param 0 (f32) vs eval_args[0] (i32) | verify/type 面 |
  | view-escape | 031-paint | 整 owned 元素当值读 | 所有权车道 |
  | `mir.clone-type` | filetree/treeview | clone 类型不匹配 | MIR/lowering |
  | 其余 | 002/003/005/007/011/015/016/018/021/023/026/028/029/032/code-editor | 各自具名首错（lex/style-call/self/None/返回注解/路由页 fn/`?T`/record/outbound/move/http.client） | 按页登记 |

- **结论**：包派生面里能靠“同 AV 装配”修的都已在 T-03b 收口；剩下 28 页不再是 T-03b 的接线问题，
  逐页归入上述能力/车道面。1097 保留原页复验与 W2 签发，T-04/T-09 待能力面回收后再走。

### 2026-11-30 r49 · T-03b 接线面收口；T-04/T-09 按用户裁定挂起

- **用户裁定**：剩余 28 页全部是能力/车道面，**T-04 复核与 T-09 合入/归档等这些面回收后再走**，
  不得以 79/107 页级结果或代表页真窗提前签 `UI-W2-AC`。
- **T-03b 状态**：接线面收口（P-01 页级闭包、P-02 部件包、P-03 记录身份、P-04 `print`/`toast` 缺席、
  split/imports/promotion 平权），但页面未全绿，T-03b 行保持 open，不勾。
- **挂起前置**（全部满足才启动 T-04）：
  1. D-1097-08（017/020/030 usage-derived 元素形状或动态列表载体）；
  2. D-1097-09/10/11（027 `auto.*` 宿主原生、019 路由宿主、022/031-image future）；
  3. 1167 `list_remove` 车道扩展（038）；
  4. lowering f32 文本显示（025）、verify 参数提升（041）、view-escape（031-paint）、
     MIR clone-type（filetree/treeview）等逐页具名面；
  5. 剩余页的 V-AC-WAVE2 真窗收据（当前只有 `widgets/alertdialog` 代表页）。
- **本行之后不改代码**：1097 在能力面回收前保持 executing + 簿记，不进入复核/合入。
  **2026-11-30 r50 澄清**：该句只约束 T-04/T-09；T-03 的页级清理继续（用户追问后继续清页）。

### 2026-11-30 r50 · T-03 继续清页：002 转绿（80/107），015/023/038 首错前移

- **f-string 脱糖**（auto-ui `3d16127e`）：AC 页单元此前没过 `desugar_units`，002 的反引号模板在 lexer
  被拒；接同一 helper 后 **002-counter 转绿**，WAVE2 **79 → 80/107**。
- **可选契约的 `None`**（auto-ui `fb80a5b4`）：生成器写 `~?T` 函数里的裸 `return None` 推断不到内层
  类型；改为先绑带注解的 `?T` 局部再返回。015-notes 越过 `None`，前移到 `move-required`。
- **包内记录名**（auto-lang `f9ca9b84b1`）：`derive_event_items` 用空 `base_items` 覆盖了传入的
  `record_names`，包侧又用单源解析器重扫（`use`/store 单元全失败），导致 `User` 等记录一个都收不进；
  改为从绑定器 `type_origins` 取并与 `base_items` 合并。023-realworld 越过 `no type named User`，
  前移到 router navigation（同 019）。
- **`list_remove` 降级**（auto-lang `a187302ffb`）：Stateful 车道补 `mn_coll_list_remove` 调用分支
  （与 `ListGet` 同形）。038-minesweeper 越过该指令，前移到 `PLAN-1167 T-01b2` 的 owned 元素桥。
- **回归**：`ace-core --lib` 124 过 / 2 红（干净 master stash 同样红）；auto-ui `ace_node_desktop_ac`
  **20/20**（首次红是并发清理了 `target/ace-node-desktop/out` 与 text-runtime lib，重建后全绿；
  text runtime 改用工作树 `experimental/ace/target/runtime-release`）。
- **剩余 27 页**：017/020/030 裸 `[]`（D-1097-08）、021 `?Article`、016 返回注解、018 路由页组合、
  019/023 路由宿主（D-1097-10）、022/031-image future（D-1097-11）、027 `auto.*`（D-1097-09）、
  025 f32 文本、031-paint/026/029 view/move、041 参数提升、code-editor/treeview/filetree 等。

### 2026-11-30 r51 · style 折叠抽成可复用 pass：007 转绿，WAVE2 81/107

- **实现**（auto-ui `6e985d43`）：把组件 prep 内嵌的本地 style 折叠抽为
  `fold_local_style_declarations(src, project_root)`——字面量/别名/参数化声明按源序解析，
  依赖样式从 `pac.at` 的 `dep` 根读取；声明行等长空白化，引用位换成字面量，**`use` 行保持
  原样**供包绑定器使用。`ac_page_units` 在 f-string 脱糖前对每个单元运行该 pass。
- **结果**：007-stats-board 的 `style stat_value = section_title(…)` 不再到达 AGE 面；
  **007 转绿，WAVE2 80 → 81/107**，恰好一处变化、无回归（`wave2-p07-107.json`）。
- **测试**：新增 `plan1097_folds_local_styles_for_the_package_entry`（参数化依赖样式、别名、
  声明空白化、`use` 行保留、注释不动）；`ace_node_desktop_ac` 20/20。
- **剩余 26 页**：同 r50 清单去掉 007；下一批继续 016/021/041 与 capability 面。

### 2026-11-30 r52 · 016 诊断：AGE 返回注解面与 Auto 面不通用，且注解后仍有所有权墙

- **AGE 面**：`calendar_util.build_month_grid` 缺返回注解，AGE 包 parser 在解析期直接
  `source.unsupported: function return type annotation … is required`。
- **复用 Auto 推断受阻**：`parse_packages_front_auto` 解析同一单元在 `[12]int` 局部拼写处
  `source.unsupported: locals must be initialized at declaration`（偏移 1399）——Auto 包面与 AGE
  作者面的局部拼写不通用，`complete_auto_signatures` 无法直接复用。
- **加注解诊断（临时改源、已回退）**：补 `type CalendarCell { … }`、`[]CalendarCell` 返回与
  `var cells []CalendarCell = []` 后，首错前移到 `bind source.move-required:
  app::calendar_util:114:15: an owned element value must be a whole-local .move or a fresh construction`
  ——即使注解可推，016 仍有 owned 元素所有权面。
- **结论**：016 需要“AGE 面返回注解推断 + owned 元素所有权”两个面，不是单一接线修复；本轮不加代码，
  WAVE2 保持 **81/107**。诊断证据：`wave2-diag-016.json`；源与 core 探针已回退。

### 2026-11-30 r53 · 重复 `on` handler 合并：code-editor 越过重复门，前移到 AC-HOST

- **实现**（auto-lang `05e92af9ef`）：root 事件车道把同消息的多个 `on Msg` 体按声明序合并
  （stmts/assigns/channel_calls 顺序拼接；参数形状或 unprojected 体不同仍具名拒）；非 root 面
  保持单 handler 严格门（plan979 重复用例 30/30 不变）。
- **结果**：`widgets/code-editor` 越过 `source.age.component-duplicate`，前移到
  `mn.unsupported.widget-host: auto.widget.editor.cursor-line.v1`（需要 AC-HOST widget 服务，
  能力面 D-1097-13）。WAVE2 仍 **81/107**、无回归（`wave2-p08-107.json`）。
- **回归**：`ace-core --lib` 124 过 / 2 红（master 既有）；`ace_node_desktop_ac` 20/20。

### 2026-11-30 r54 · 016 所有权墙定位：模块 fn 的 push 元素复用借用文本

- 注解后首错 `app::calendar_util:114:15` 的具体行：
  `cells.push({ label: d.to_string(), date: ds, is_other_month: true, cell_class: day_style(ds == today, ds == selected, true) })`。
  `ds` 是借用的 `str` 局部，被放进 owned 元素字段后同一字面量里又复用（`ds == today`）——需要
  clone/move 归一。store 体已有 `normalize_store_element_ownership`，**普通模块 fn** 没有对应归一。
- 结论：016 = AGE 返回注解推断 + 模块 fn 的 owned 元素归一（两处语言/所有权面）；本轮仅诊断，
  源已回退，WAVE2 保持 81/107。

### 2026-11-30 r55 · owned 元素归一落地：016 的 calendar_util:114 move-required 消除

- **实现**（auto-lang `9c23315cac`）：resolver 的 `check_push_value` 把推入 `[]Record` 的 `{ … }` 对象字面量
  视为该记录的 fresh 构造：键必须恰好覆盖每个字段一次；AGE 执行面擦成 `Dyn` 的字段按声明字段型物化；
  借用 `str` 值经 `.to(Str)` 拥有（同一字面量里复用的局部保持可读）。不匹配时保留具名 move-required。
- **016 验证**（临时给 `calendar_util` 补 `CalendarCell` 注解、已回退）：`calendar_util:114:15` 的
  `move-required` **消除**，首错前移到 `app::app:67:30: no local named self`（computed view-data 绑定面，
  与 D-1166-03 同族）。证据 `wave2-diag-016d.json`。
- **回归**：`ace-core --lib` 124 过 / 2 红（master 既有）；`age_package` conformance 18/18；新增
  `an_object_literal_pushed_into_a_record_list_is_a_fresh_construction`；`ace_node_desktop_ac` 20/20；
  全量 WAVE2 **81/107**、无回归（`wave2-p09-107.json`）。
- **016 剩余**：AGE 返回注解推断（D-1097-12）与 computed view-data 绑定面；本轮的 owned 元素归一已完成。

### 2026-11-30 r56 · AGE 返回注解推断落地；016 定位到 computed view-data 跨单元类型面

- **实现**（auto-lang `e936f57255`）：AGE 作者面缺返回注解时不再解析期拒绝，标 `Inferred`；
  绑定器收齐全部单元后用**跨单元签名种子**跑 `complete_with_seed` 补全（单元自身声明优先），
  无法推断的体保留具名 `source.inference`。新增单测
  `an_unannotated_package_function_infers_its_return_type`。
- **016 原始语料**：解析期注解拒绝消失，首错变为
  `source.inference: the return type of __age_p_hidden_computed_0_0_days cannot be inferred`
  （`build_month_grid` 的 `var cells = []` 局部无元素类型）。
- **016 + 临时 CalendarCell 注解（已回退）**：首错为
  `bind source.module-symbol: unknown type CalendarCell`——page-only 的 computed 求值函数
  （`days => build_month_grid(...)`）的推断返回引用了**另一个单元**的记录类型，入口绑定看不到它。
  这就是 `app::app:67` 的 computed view-data 绑定面：page-only evaluator 的跨单元类型可见性
  （运行期该函数会被 AC 事件程序丢弃，但绑定期仍需可见）。
- **回归**：WAVE2 **81/107**、无回归（`wave2-p10-107.json`）；`ace-core --lib` 126 过 / 2 红
  （master 既有）；`age_package` 18/18；`ace_node_desktop_ac` 20/20。诊断证据
  `wave2-diag-016g.json`。

### 2026-11-30 r57 · 模块 fn 局部列表推断落地：016 越过 `days` 推断错误

- **实现**（auto-ui `6b612d4a`）：新增 `infer_fn_list_locals`——`var cells = []` + 同构对象字面量
  push 时，逐字段推断类型（字面量/文本方法/已注解或可递归推断的局部/同单元 fn 返回/整数算术），
  在首个 item 前合成 `type CellsRow { … }` 并把局部改写为 `var cells []CellsRow = []`；形状不唯一或
  推不出时保持源码不动。AC 页单元在 style 折叠前逐单元运行。
- **补全顺序**（auto-lang `0128afb980`）：包级 AGE 签名补全改为**固定点多轮**——每轮刷新跨单元
  种子，直到 `Inferred` 槽位数不再下降；停滞轮返回具名 `source.inference`（partial write 不再清错）。
  computed 条件推断保持原 `source.inference` 合同（`age_package_infers_computed_conditional_results` 通过）。
- **016 结果**：`days` 推断错误 **消除**，首错前移为
  `bind source.module-symbol: unknown type CellsRow`——page-only computed 求值函数的**跨单元类型可见性**
  面（运行期该函数会被丢弃，绑定期仍需要类型可见）。证据 `wave2-diag-016k.json`。
- **回归**：WAVE2 **81/107**、无回归（`wave2-p12-107.json`）；`ace-core --lib` 126 过 / 2 红
  （master 既有）；`age_package` 18/18；`ace_node_desktop_ac` 20/20；新增单测
  `plan1097_infers_a_module_fn_local_list_record`。

### 2026-11-30 r58 · page-only 求值器类型桥落地：016 前移到 computed view-data 叶

- **实现**：新增 `ac.source.page-only-type-bridge/1`（auto-ui `74aec225` 由 AC 引擎声明；
  auto-lang `b609498c48` 在绑定器实现）——对含 `__age_p_hidden_` 前缀的 page-only 求值器，
  若其签名引用的记录既未在本单元声明、也未被 import，则从兄弟单元注入一份**单元本地**声明副本
  （仅当其字段类型已可见）。AC 事件程序随后丢弃这些求值器，副本不进入事件程序；AV 车道不带该
  capability。import 守卫避免“已导入类型再注入”的 `module-duplicate-declaration`。
- **016 结果**：`unknown type CellsRow` **消除**，首错前移为
  `bind source.undefined: app::app:67:30: no local named self`（`text .month_label` 的 computed
  view-data 叶求值面，D-1166-03 同族）。证据 `wave2-diag-016m.json`。
- **回归**：WAVE2 **81/107**；全量对比仅 016 首错前移（filetree/treeview 为既有 MIR clone-type
  摆动），015/021/027/028/029 回到各自原首错，无 duplicate 回归（`wave2-p14-107.json`）；
  `ace-core --lib` 126 过 / 2 红（master 既有）；`ace_node_desktop_ac` 20/20。
- **016 剩余**：computed view-data 叶在事件车道的求值（`self` 绑定物化），属 D-1166-03 视图数据面。

### 2026-11-30 r59 · 016-calendar 转绿（WAVE2 82/107）：computed 叶内联 + 集合运行时链接

- **computed 叶内联**（auto-lang `394bee8509`）：包 AGE 投影此前只把 `computed` 成员内联进 handler
  （`inline_package_handler_computed_members`），文本叶/视图项沿用单源路径的
  `inline_computed_members` 补上——事件车道不再看到 `self.month_label` 读。
- **集合运行时链接**：`support_lib_plan` 原来只在 list 状态 cell 或 AC-HOST 存储时链 collections；
  内联后的 computed 表达式可以在**无 list cell** 的情况下构造/返回列表（`build_month_grid`），
  现按 lowered MIR 指令判定（`module_needs_collections`）。
- **结果**：**016-calendar 构建、装载、读回全通过**；WAVE2 **81 → 82/107**。首错前移：
  011 → `mir.move-type`，026/027/029 → `style-call`；无任何页由绿转红（`wave2-p15-107.json`）。
- **回归**：`ace-core --lib` 126 过 / 2 红（master 既有）；`age_package` 18/18；
  `ace_node_desktop_ac` 20/20。
- **D-1097-12 关闭**：AGE 返回注解推断、模块 fn 局部列表推断、owned 元素归一、page-only 类型桥与
  computed 叶求值均已交付，016 在 WAVE2 构建并读回。

### 2026-11-30 r60 · style-call 误判收窄：026/027/029 回到真实首错

- **根因**：016 的 computed 内联把导入函数调用放进 view 树（026 的 `for n in filter_tree(...)`），
  而 style 投影对**任何**“被导入名作 callee”的调用都报 `source.age.style-call`，不看 entry key。
- **修复**（auto-lang `e4128be9c8`）：该拒收窄到 `entry_key == "style"`；其它 entry 的导入函数调用
  是普通视图数据。本地字面量样式调用仍拒。
- **结果**：026 → `view-escape`、027 → `unknown module auto`、029 → `move-required`（各自真实首错）；
  WAVE2 **82/107**，无页由绿转红（`wave2-p16-107.json`）。
- **回归**：`ace-core --lib` 126 过 / 2 红（master 既有）；`age_package` 18/18；`ace_node_desktop_ac` 20/20。

### 2026-11-30 r61 · 026/029 所有权面定位：fn 局部列表的元素型推断缺口

- **026 `view-escape`**：`sl.push(r)` 中 `sl` 是 `var sl = []`，被动态空列表规则定成 `List<Str>`；
  `r` 是 `for r in .customers` 的**记录元素视图**（`elem=StrOwned`、`vt=Rec`、whole=true）。
  推送拷贝不能修（元素型本身错），需要**从循环源列表的元素型推断 `sl`**（`customers` 的元素记录）。
- **029 `move-required`**：`dlist.push({ name: d.name, rel_path: d.rel_path })`，元素来自 JSON
  `data.dirs` 的 `d`；对象字面量字段是元素字段投影，`dlist` 元素型未定。
- 试验过“整元素视图按值拷贝入同型列表”，对 026 无效（elem 是 StrOwned 而非记录型），已回退，
  未留代码。两页仍以各自首错失败，WAVE2 保持 **82/107**。
- **归口**：fn 局部列表的元素类型推断扩展（从 `for <v> in <list>` / JSON 元素的已知型传播），
  记 D-1097-14；属 T-03b 已有 `infer_fn_list_locals` 的下一刀，不是新载体。

### 2026-11-30 r62 · D-1097-14 试做结论：026 需要异构/动态行，而非记录合成

- 实现了按声明作用域的循环来源推断（026 有 5 个同名 `var sl`，分别遍历 customers/products/orders/
  categories/employees），并让 `infer_element_type` 在已见字面量形状时跳过未定型 push
  （`.customers.push(r)`）。结果：026 的 `sl.push(r)` 从 line 259 前移到 line 351 等，但暴露出
  **多表异构行**：同名 `sl` 在不同 handler 里承载不同列形状，且 `.resRows` 等处的字面量列类型
  不一致（`ResRow.col1` i32 vs Str），记录合成方向会制造新的型错误。
- 结论：026 的正确模型是**动态/异构行列表**（Dyn 元素）或逐页边界，不是合成记录；029 的
  `dlist` 同样来自 JSON 行。试验改动（scoping + 容错 + 循环来源）**已全部回退，无代码保留**；
  WAVE2 保持 **82/107**。
- D-1097-14 更新：关闭条件改为“提供可读回的动态行列表载体，或按能力面/合同具名排除 026/029”。

### 2026-11-30 r63 · 026/029 按合同收口：`dyn`/`object` 列表元素的既有具名边界

- **合同依据**：[native-instance-state.md](../specs/auto-ac/native-instance-state.md) §8「未交项」明载：
  **`dyn`/`object` 列表元素与嵌套 `List`/变体元素仍无宿主值型（装载期具名拒）**。026 的同名 `sl`
  在 5 个 handler 承载不同列形状、029 的 `dlist` 来自 JSON 行——两者都要求**动态/异构行列表**
  （dyn/object 元素），正落在该边界内，不是所有权车道或包派生的缺陷。
- **收口**：**026-database、029-photo-gallery 登记为 AC W2 的合同具名排除**（不计 PASS、不进
  已验证通项），引用上述规范条款；D-1097-14 以“合同边界”关闭。
- **分母**：WAVE2 **82/107**（`wave2-p16-107.json`）；25 个失败中 **2 页为合同排除**，实际待清
  **23 页**（含 011 `mir.move-type`、027 `auto.*`、其余能力/所有权面）。
- 无代码改动；两 worktree 干净。

### 2026-11-30 r64 · 011/038 页级清障：视图→owned 绑定、ListRemove 出口、列表 ABI、f32 显示

- **011 `mir.move-type` 根因**（auto-lang `ea583908d3`）：Auto profile 把 `str` 定为 **owned text**，
  而 `input.slice(i, i+1)` 是 StrView；`var ch str = <view>`（以及赋值）原本落 `Move`，被 MIR 验为
  `move from type 9 (StrView) into type 0 (Str)`。修正为视图绑定/赋值走 `StrToOwned` 物化
  （`lowering/src/hir_adapter.rs`，Let 与 Assign 两处）。
- **同一页暴露的两个车道缺口**（同提交）：
  1. `apply_top(nums, ops)` 把列表传参——mn 私有 ABI 的实参/结果 arm 缺 `List`：实参按 I64 句柄
     载体传入（被调方 param cell 以 owned=0 别名，跨单元不释放），列表结果按 owned cell 采纳，
     `ListInsert` 落 `mn_coll_list_insert`（025 的 `split`/insert 面先行受益）。
  2. `nums.push(result.to_string())` 的 **f32 文本显示**：新增
     `ac_rt_own_display_f32`（core 的最短往返定点十进制；NaN/inf/-inf 同解释器/TS），
     native 文本显示 arm 接 f32 载体。文本运行库与 in-process collections 运行库均已重建。
- **038 一并转绿**：stateful `ListRemove` 出口由借用视图改为从运行期 Cell **转移**出 owned 元素
  （`native/src/lower.rs`）。
- **auto-ui**（`11295669`）：`normalize_owned_text_lists`（`List<str>`→`List<Str>`）接在
  `ac_page_units` 单元 prep 的最前（包车道承载 owned text；`remove(…)` 的借用元素不能移入
  `var x Str`）。
- **结果**：WAVE2 **82 → 84/107**，`011-calculator`、`038-minesweeper` 构建/装载/读回全通过；
  与 p16 逐页比对**无页由绿转红**（`wave2-p17-107.json`；补入列表结果/insert 后
  `wave2-p18-107.json` 仍 84/107、无回归）。025 越过 `name_key`/f32/insert 前移到
  `auto.json.stringify.v1` 的 AC-HOST 面（D-1097-13 同族），未转绿。
- **回归**：`ace-core --lib` **126 过 / 2 红**（master 既有）；auto-ui `ace_node_desktop_ac`
  **20/20**（`--test-threads=1`；默认并行下 6 例窗口/宿主互扰，隔离重放全绿，按环境归因）；
  `cargo t ace-native` 384/387，3 红均为 `sched_m2_1067` 的 `mn_pio_*` 缺符号
  （D-1129-06 默认工具档既有，已在本轮主检出复现同样 3 红）。
- **分母**：84/107 中 2 页（026/029）为合同排除，实际待清 **21 页**；T-04/T-09 仍按用户裁定挂起。

### 2026-11-30 r65 · 031-paint 诊断：两处 lowering 缺口已定位（试做回退，首错到 AC-HOST）

- **首错**（`wave2-p19` 前）：`component-mir: mir.use-after-move: read of moved slot ch1 (view source)`。
  真语料 `paint_color.at`:47-51 为 `var ch1 str = raw.substr(i2, 1)`、`var up1 str = ch1`；
  Auto profile 的 `str` 是 owned text，`var x str = <whole-local read>` 在 Let/Assign 走 `Move`，
  把源局部转移走，后续读 `ch1` 即 use-after-move。正确语义是 **值拷贝（Clone）**。
- **第二处**：修掉后前移到 `pxs[i]`（`List` 动态元素）的 ListGet——dst 是 `Dyn`（再 `DynTake` 到
  owned Str）或直接是 owned Str 时，`def_element` 只认标量/宽标量。owned Str 需要
  “`mn_coll_str_copy` → `ac_rt_own_from_lit` + 释放 list_get 的 retained Cell”，Dyn/List/Place
  需要采纳 Cell 镜像。
- **试做结果**：两处按上述实现后，031 越过 `mir.use-after-move` 与列表元素读出，首错前移到
  `mn.unsupported.widget-host: auto.json.parse.v1 needs the hosted widget-host service (AC-HOST)`
  （`on_PickCommitted`）——与 025 的 `json.stringify.v1` 同属 D-1097-13 服务面；WAVE2 仍
  **84/107**，p18→p19 逐页无增无减、无页转红（`wave2-p19-107.json`）。
- **处置**：试做改动（`hir_adapter.rs` 的 Let/Assign 值拷贝判定、`lower.rs` 的 ListGet Str/Dyn
  元素桥）**已回退，不入库**（无页转绿）。缺口记 D-1097-15，作为 AC-HOST 服务面落地时的同批前置；
  两 worktree 干净。

### 2026-11-30 r66 · 019/023 导航请求进事件态车道（首错前移到 future）

- **最小复现**：019-video-app / 023-realworld 的 `navigate` handler 在组件面被
  `source.age.handler-navigation` 拒收。根因是 `behavior_check_fn` 与根事件车道的
  `HandlerLocals` 把 navigation 绑在 `package_lists`（包列表面）上，而 AC 的
  state-root/可装载模块车道走的是组件面（false），于是路由应用被整页拒收。
- **修复**（auto-lang `53007345bc`，`age_component.rs`）：
  1. `derive_event_items` 在根/可装载车道为有 navigation 的节点追加隐藏
     `List<str>` model cell `__age_p_hidden_navigation`；每 handler 发 per-dispatch
     队列，并把队列写回该字段再统一提交（导航请求可从状态读回）。
  2. `behavior_check_fn` 与场景面按节点实际 navigation 放行（不再依赖
     `package_lists`）；带 navigation 体的 program 升 Collections profile。
- **结果**：019/023 越过 navigation 拒收，首错前移到
  `verify source.type-mismatch: expected list/record, found future`（019 七处、023 二十处）
  ——即 D-1097-11 的 future/调度面，未转绿。WAVE2 仍 **84/107**，p19→p20 无页增减、
  无页转红（`wave2-p20-107.json`）。
- **边界**：隐藏 cell 只保证“请求从状态可读回”；宿主把该队列消费成真实路由动作仍是
  D-1097-10 的宿主入口（随 AC-HOST 车道回收），本条不宣称真窗导航已通。
- **回归**：`ace-core --lib` **126 过 / 2 红**（master 既有）；auto-ui
  `ace_node_desktop_ac` **20/20**（`--test-threads=1`）。

### 2026-11-30 r67 · 015-notes 的 owned 文本 push：按值拷贝/动态提取（首错前移到 future）

- **最小复现**：`notes_store.at` 的 `tl.push(t)`（循环元素视图）与
  `.all_tags.push(req["tag"])`（Dyn `ObjectGet`）被 owned 元素规则以
  `source.move-required` 拒收；多处同类。
- **修复**（auto-lang `4ee63e3ed1`，`resolve.rs::check_push_value`）：age package 面的
  owned `Str` 元素 push 按 let 绑定同一值语义处理——owned 局部/整元素视图走
  `copy_legacy_text_local`（clone/物化），`Dyn` 值走 `coerce_dynamic`（`DYN_TAKE`），
  `DynCast` 右值按 owned 临时接受；显式 `.move` 与新鲜构造的分支不变。
- **结果**：015 的全部 `move-required` 消除，首错前移到
  `verify source.type-mismatch: expected list, found future`（32 处）——与 019/023
  同归 D-1097-11。WAVE2 仍 **84/107**，p20→p21 无页增减、无页转红；029 的首错文本
  随同一路径变化（仍属合同排除，不计 PASS）。
- **回归**：`ace-core --lib` **126 过 / 2 红**（master 既有）。

### 2026-11-30 r68 · D-1097-11 future 承载面定位：AC 事件车道无 await/后端服务入口

- **最小复现**：015-notes `on Init { .notes = list_notes() }`；`list_notes` 来自
  `back.api`（`#[api]` 端点）。auto-ui 的 `ace_back_api` 为前端生成的客户端声明返回
  `~T`（single-layer future），调用方需 `.await`；AC 事件程序直接以 future 值赋给
  `[]Note` 字段，verify 报 `expected list, found future`（015 32 处、019 7 处、023 20 处）。
- **车道现状**（native `lower.rs`）：stateful 面只承 `auto.widget.storage.get/set.v1` 与
  `auto.widget.time.now-sec.v1` 三个内置服务；`MirInstr::HttpCall` 一律
  `http.client/1 calls are outside the native surface`，`Sched*`（含 `SchedAwait`）仅在
  `LowerMode::Sched` 车道可发射。即 AC 事件车道**没有任何后端/HTTP 服务入口，也没有 await 承载**。
- **结论**：D-1097-11 不是 resolver 的类型小缺口，而是 AC-HOST 的异步/后端服务能力面：
  需要 (a) 宿主服务注册（back.api 端点 / http.client）与 (b) 在 stateful 车道把
  `Await` 落成该服务的同步/回调桥。属 D-1097-13 同族、需要在宿主侧设计后落地。
- **附带探测**（未入库，已回退）：treeview/filetree 的
  `List<TreeNode> = [ {…} ]` 模型初值给了声明元素型后，克隆错消失但暴露
  `mir.dyn.whitelist: DYN_TAKE type operand 7 is outside the erasable closure`——
  对象字面量转记录时嵌套列表字段仍走 `DynPack/DynTake` 聚合路径，需在 lowering 直接构造
  嵌套列表（记 D-1097-16）。两 worktree 干净。

### 2026-11-30 r69 · 事件态车道承接对外消息/focus；028 与 031 首错各前移一层（WAVE2 仍 84/107）

接续上一会话中断处的 WIP（导航队列扩展到 `send`/`ui.focus`，含未清调试打印）。auto-lang 提交 `5d1813e11f`
（`plan-1097-dev`）；auto-ui 本轮无改动。

- **事件态车道承接对外消息与 focus**（`age_component.rs`）：r66 只把 navigation 请求作为 per-dispatch 隐藏
  `List<str>` cell 承载；本轮把 `__age_p_hidden_outbound`（`send`）与 `__age_p_hidden_focus`（`ui.focus`）纳入同一
  机制（根/可装载车道各发一个隐藏 cell，handler 入口清空队列、出口随 model 一起提交；`behavior_check_fn` 与
  profile 升档同步放行）。**根因更正**：隐藏字段的追加点必须在 handler 集合定稿之后——重复 `on Msg` 的合并
  与视图 lambda 铸隐藏 handler 都发生在旧追加点之后，028 的对外消息正出自这些 handler，于是追加时
  `has_messages` 为 false、到 handler 循环才为 true（派发时 `no local named __age_s_0___age_p_hidden_outbound`）。
- **无类型列表行的文本读取**（`resolve.rs`）：`scored[best].title.slice(0, 1)` 的接收者是擦除值（Dyn），AV 面
  按运行时值派发；AC 类型车道对 Dyn 接收者无文本方法。文本方法把 Dyn 接收者经**受检 DynTake** 物化为 owned
  文本（非文本值运行期具名 trap）；`storage.set(key, nr[i])` 的 Dyn 实参在声明形参为文本时同样物化后重查
  重载。与 r67 的 push 先例同一交叉面。
- **owned 文本的整局部读按值拷贝**（`lowering/src/hir_adapter.rs`，D-1097-15 缺口 1 落地）：`let label =
  if c { "x" } else { group }` 在 Let/Assign 走 `Move`，源局部被转移后 `group` 再进对象字面量即
  `mir.use-after-move: read of moved slot __age_hl_0_0_51_group (dyn-pack source)`。现 dst 为 owned `Str`
  且源是具名局部槽时发 `Clone`（仅 owned profile；临时值与显式 `.move` 不变）。
- **结果**：WAVE2 **84/107 不变**，p21→p22 逐页**无页转红**（`wave2-p22-107.json`）。两页首错前移但未转绿：
  - **028-launcher**：`handler-outbound`／`handler-focus` → 绑定层 12 处 `no local`／`slice on Dyn`／
    `storage.set (str, Dyn)` → MIR use-after-move → 现
    `mn.backend.lowering: slot 19: type 2 (Some(List(ListTypeRef { elem: 0 }))) is outside the mn data/owned surface`
    ——记录字段内嵌套 `List`，mn 布局面（`native/src/layout.rs`）只认标量/文本/嵌套记录。与 **D-1097-16**
    （嵌套列表字段的构造/载体）同族，记入该债务。
  - **031-paint**：`mir.use-after-move: read of moved slot ch1` → 现
    `d_p3_appm11_paint_color_px_node: PLAN-1167 T-01b2: str/record list elements need the owned-node bridge`
    ——D-1097-15 缺口 2（列表元素读出），r65 的定位成立。
- **判别力**：新增 `acmod_package_lane::an_event_lane_carries_outbound_and_focus_requests_from_merged_handlers`
  （两个 `on Set` 合并为一个 handler、第二块含 `send`＋`ui.focus`；断言两个隐藏 cell 入 receipt、handler 唯一、
  派发返回 0 并提交字段）。负控：暂存该修复后用例**红**（构建被 `verify.ownership-required`/
  队列缺失拒），恢复后绿。Dyn 文本与值拷贝两处无独立单测，证据为 028/031 两页的首错前移。
- **回归**：`acmod_package_lane` 5/5；`cargo t ace-native` 388 run / **365 过** / 23 红 / 19 跳过（23 红＝
  `sched_m2_1067` 22 条 D-1129-06 ＋ `console_out_native_1041` 1 条 D-1142-05，默认工具档既有基线）；
  `ace-core --lib` 126 过 / 2 红（master 既有）；auto-ui `ace_node_desktop_ac` **20/20**
  （`--test-threads=1`）。
- **环境备注**（影响复现）：oracle 与宿主套件需要三个前置——`ACE_TEXT_RUNTIME_LIB`（`target/runtime-release`）、
  `ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`（**`target-runtime-ip/runtime-release`**，`in-process` feature 构建；
  误用普通 `target/runtime-release/ace_collections_runtime.lib` 会被导入审计以 `ExitProcess` 拒）、
  `ace_node_desktop_window --prep-only` ＋ `ACE_NODE_DESKTOP_PREPARED_RUSTC`。本轮首次全跑时三者均缺，
  已逐一对照确认是环境而非回归（011 在错误库下红、正确库下绿）。
- **未做**：D-1097-16（嵌套列表字段）与 D-1097-15 缺口 2（列表元素读出）的 lowering 实现；两 worktree 无
  auto-ui 改动。T-04/T-09 仍按 r49 裁定挂起。

### 2026-11-30 r70 · D-1097-16 落地：记录值内的嵌套 List 载体（028 再前移一层，WAVE2 仍 84/107）

auto-lang 提交 `3e8a710171`（`plan-1097-dev`）；auto-ui 无改动。

- **定位**：028 的拒绝来自 `ApplyFilter` 内 `command_results.push({… keywords: [], …})`——对象字面量铸成的
  行记录带 `keywords: List` 字段（记录 `t_rec_…_PaletteCommand`），mn 的布局面只认标量/文本/嵌套记录。
- **实现**（`native/src/layout.rs`、`lower.rs`）：`List` 字段按 collections `Cell { bits, owned }` 镜像占 16B/8 对齐，
  成为记录里与 `Str` 路径并列的 owned 叶；新增 `list_field_paths`，在 Str 路径的全部消费点同构接入：
  入口清零、出口清扫（`mn_coll_drop`）、`Aggregate`（转入＋嵌套记录操作数清零）、`FieldSet`（旧节点 drop、
  新值转入）、`FieldMove`、`Move`、`Drop`、`Clone`（`mn_coll_clone` 受检引用拷贝）；字段读（`FieldGet`）取
  引用拷贝；记录进列表节点时列表字段按引用共享（`fill_record_node`）。仅 wide-carrier 车道，其余车道具名拒。
- **状态根边界**：根内的**记录 cell**带嵌套列表字段时具名拒（`acmod.state.unsupported-carrier`）——根按
  `str_offsets` 逐叶释放/读回，尚无嵌套列表叶的形式；避免释放时泄漏节点。
- **顺带修的既有缺口**：状态根延迟释放队列容量估计只数 `Str` 槽，不数带 `Str` 字段的记录槽；构造记录临时值的
  handler 会溢出并污染 epoch（`-31`）。估计器改为按"文本叶"计数（文本槽 1、记录槽按 Str 路径数）。
- **判别力**：新增 `acmod_package_lane::a_record_field_holding_a_nested_list_builds_replaces_reads_and_shares`
  （构造带 `["a","b"]` 的记录 → 整记录 `move` 替换 → 读 `u.tags[1]` 得 `b` → 推入 `List<Tagged>`）。负控：暂存
  lowering 改动后用例在布局处红（`type … List … outside the mn data/owned surface`）。用例为**单次派发**——见
  D-1097-17。调试期间逐项二分（仅构造／仅读／仅 move／仅 push 各自绿），并用运行库 trace 取到真实计数。
- **结果**：WAVE2 **84/107 不变**，p22→p23 逐页无页转红（`wave2-p23-107.json`）。
  - **028-launcher**：越过嵌套列表布局，现停在
    `object/dynamic slot type 8 (Nil) … fn d_p15_…_palette_commands`——同一 handler 内 `.ranked = []` 重赋值后该列表
    的 HIR 元素型为 `Nil`，`for item in .ranked` 的 `ListPlace`/`PlaceGet` 结果槽即 `Nil`。属列表元素型推断
    （D-1097-14 同族），记 **D-1097-18**。
  - **treeview/filetree**：未变——它们停在更早的 `mir.clone-type: clone from type 37 into type 3`（filetree 40→7），
    尚未走到嵌套列表布局；r68 记的 `mir.dyn.whitelist` 要在给了声明元素型之后才出现。D-1097-16 的**载体层**已
    落地，**构造/元素型层**仍 OPEN。
- **回归**：`acmod_package_lane` 6/6；`cargo t ace-native` 389 run / **366 过** / 23 红 / 19 跳过（23 红＝`sched_m2_1067`
  22 条 D-1129-06 ＋ `console_out_native_1041` 1 条 D-1142-05，基线）；`ace-core --lib` 126 过 / 2 红（既有）；
  auto-ui `ace_node_desktop_ac` **20/20**。
- **环境备注**：本轮中途 worktree 的 `experimental/ace/target/runtime-release` 与 auto-ui 的
  `target/ace-node-desktop/out` 被清掉（非本会话操作），表现为"tool identity 路径不存在"/"prepared Rust provider
  missing or stale"。已按原配方恢复（`tests/text-runtime` 下 `cargo build -p ace-text-runtime --profile
  runtime-release --locked`；`ace_node_desktop_window --prep-only`，**不带** `ACE_NODE_DESKTOP_PREPARED_RUSTC`，
  该变量只在跑测试时设），恢复后三套均回到基线。
- **未做**：从列表读回带嵌套列表的记录（D-1097-15 缺口 2 的元素读出桥，记录元素在 mn 里是 Cell 镜像而非布局字节）；
  根内记录 cell 的嵌套列表叶形式；treeview/filetree 的元素型/构造层。

### 2026-11-30 r71 · D-1097-18 落地并更正：`Nil` 入口占位值的载体（028 到 AC-HOST 具名边界，WAVE2 仍 84/107）

auto-lang 提交 `950a81c329`（`plan-1097-dev`）；auto-ui 无改动。

- **更正 r70 的归因**：r70 把 028 的 `Nil` 槽记成"`.ranked = []` 重赋值后列表元素型为 `Nil`"，**不对**。实测（按槽转储）该槽只被
  `Const Nil` → `DynPack` 使用：`Dyn` 类型局部以 resolver 的入口占位值初始化（`agg_lower::dummy_expr_for_vt(VT::Dyn)` ＝
  nil→Dyn），函数是页面 `command_palette` 包模块的 `palette_commands`。空列表重赋值的元素型推断不是这一层的原因。
  债务表 D-1097-18 已改写。
- **实现**（`native/src/lower.rs`）：wide-carrier 车道上 `Nil` 槽＝零 Cell（16B）；`Const Nil` 写零；`DynPack` 的源为 `Nil` 时以空 Cell
  ＋ Nil 描述符打包——与动态车道（`collections_lower`）既有的零字做法一致。
- **结果**：WAVE2 **84/107 不变**，p23→p24 逐页无页转红（`wave2-p24-107.json`）。**028-launcher** 越过该槽，
  `ApplyFilter` 整个 handler 完整通过 lowering；首错现为
  `mn.unsupported.widget-host: auto.json.stringify.v1 needs the hosted widget-host service (AC-HOST) and outside this lane`
  ——与 025 同属 **D-1097-13**（AC-HOST 服务面），是具名边界。即 028 的编译器侧/lowering 侧阻塞已清到宿主服务面。
- **判别力缺口（如实记录）**：本改动**没有判别性单测**。三次语言内尝试（模型 `Dyn` 列表重置、带文本行的列表、入口单元内的
  模块函数）都没走到该占位路径（最后一次是入口单元里的 `pub fn` 绑定失败，写法未查清），已删除不具判别力的用例。证据仅为
  028 的页级前移与下列套件。关闭条件里的定向用例仍欠。
- **回归**：`cargo t ace-native` 389 run / **366 过** / 23 红 / 19 跳过（基线集）；`ace-core --lib` 126 过 / 2 红（既有）；
  auto-ui `ace_node_desktop_ac` **20/20**。
- **未做**：D-1097-18 的定向用例；treeview/filetree（仍在 `mir.clone-type`）；D-1097-17（延迟释放队列）。

### 2026-12-01 r72 · D-1097-18 关闭：`Dyn` 局部入口占位值的判别性用例（19 提交阶段合入 master）

auto-lang 提交 `f544af3aca`（`plan-1097-dev`）；auto-ui 无改动。

- **补齐 r71 的判别力缺口**：r71 落地了 zero-Cell `Nil` 槽但没有判别性用例。r70/r71 三次语言内尝试失败的原因是没找到
  真实源形——028 的形状是页面 `command_palette` 包模块函数里绑 `json.parse(json.stringify(item))`（`Dyn` 局部）再读字段。
  新用例 `acmod_package_lane::a_dyn_local_enters_with_the_nil_placeholder_on_the_package_lane` 照此搭：`palette` 包模块
  （`pub fn palette_label() Str`，内含该 `let record = json.parse(json.stringify("item"))`）＋入口 node 调用它。
- **判别力（双向实测）**：
  - 带 r71 修复：构建停在 **AC-HOST 具名边界**（`mn.unsupported.widget-host: auto.json.stringify.v1 needs the hosted
    widget-host service (AC-HOST)`）——`Nil` 槽已过，这正是 028 的首错，断言"拒绝点前移到服务面"。
  - 仅回退 `lower.rs` 的 `Nil` 分支（`git checkout 950a81c329^ -- .../lower.rs`，其余不动）：同一用例红在
    `object/dynamic slot type 3 is outside the mn data/owned surface`——即债务原文的槽拒绝。
  - `json` 值原语本身是 D-1097-13 的服务面，所以本车道内**不可能**构建成绿模块；"停在具名边界"就是本用例的断言形态，
    已写进用例注释。
- **关闭**：D-1097-18 关闭条件"定向用例落地并在暂存该修复时为红"满足——回退实测红、带修复实测绿。债务表与
  `KNOWN-DEBT-AND-RISKS.md` 同步改写为已关闭。
- **回归**：`cargo t ace-native` **390 run / 367 过 / 23 红**（较 r70 的 389/366 各 +1，红集不变：22 条
  `sched_m2_1067`＝D-1129-06、1 条 `conformance`＝D-1142-05；`acmod_package_lane` 7/7）；`ace-core --lib` 126 过 / 2 红
  （`source::packages::*` 两条，KNOWN-DEBT 6021/6071 记的 master 既有红，非本轮引入）；auto-ui `ace_node_desktop_ac`
  **20/20**（单线程，`ACE_NODE_DESKTOP_PREPARED_RUSTC`；未准备时 19 红是 `PREPARATION_REQUIRED`）。
- **环境**：本轮起 `experimental/ace/target/runtime-release` 与 auto-ui `target/ace-node-desktop/out` 仍在（r70 恢复后
  未再被清）。**注意** `ACE_TEXT_RUNTIME_LIB` 要指向 **prepared 清单里的 `ac_text_runtime.lib`**
  （`target/test-groups/prepared/<hash>/tools/text-runtime/ac_text_runtime.lib`），不是 `target/runtime-release/*.dll`
  ——该 crate 是 `staticlib`，没有 DLL 产物；r70 笔记里写 `.dll` 是笔误。
- **阶段合入**：本计划 r64 以来在 `plan-1097-dev` 上累积的 **19 个提交**（auto-lang）与 **8 个提交**（auto-ui）
  本轮一并合入 master，见 §9 merge 行。
- **未做**：treeview/filetree（仍在 `mir.clone-type`，D-1097-16 的构造层）；D-1097-15 缺口 2（列表元素读出）；
  D-1097-17（延迟释放队列，归 PLAN-1165 的 epoch 队列设计）；028/025 的 AC-HOST 服务面（D-1097-13）。

### 2026-12-01 r73 · AC-HOST 服务面设计草案：Design 67（两层拆分，A 层拟作 T-03c）

无代码改动；新增 [Design 67](../design/67-ac-host-service-face.md)（草案，待评审）并登记 `00-intro.md`。

- **盘点（源码级，2026-12-01）**：剩余页的宿主面分两层——**A 模块内值服务**（纯函数，输入输出都是值）与
  **B 宿主态服务**（需要宿主进程的状态或 I/O）。

  | 页 | 首错 | 用到的宿主面 | 归层 |
  |---|---|---|---|
  | 028-launcher | `auto.json.stringify.v1` | `json.parse/stringify/has_key`、`storage.*`（已交付）、`ui.focus`（已交付） | A |
  | 025-sys-monitor | `auto.json.stringify.v1` | `json.*`、`storage.*`、`back.api`（Http） | A ＋ B |
  | 031-paint | `auto.json.parse.v1` | `json.parse`、`storage.*` | A（另欠 D-1097-15 缺口 2） |
  | widgets/code-editor | `auto.widget.editor.cursor-line.v1` | 部件 action | B |

- **A 层方案**：`mn_json_parse/stringify/has_key/number_f32` 进集合运行时，操作既有 `Cell`（运行时已依赖文本运行时、
  Object/List 节点已持子 Cell），生成代码在 Stateful 的 `PlatformCall` 臂里发一条调用——与 storage/clock 同纪律；
  所有权/释放/epoch 延迟释放全部复用，不新增释放点、不改装载契约。行为合同逐项对齐
  `av-core::json_value`（整数→I32 否则 F64、Object 插入序、紧凑无空白、预算 1 MiB/256/65 536/64 KiB），
  判别力以 **AV 与 A 层 stringify 字节逐字节相等** 为硬证据。
- **B 层方向**：受控回调表（装载后、首个 handler 前一次性绑定；未绑定即 `ac.host.unbound-service`），
  同步取值（`Http.get_json`）需要挂起/恢复 handler 帧——与 **D-1097-11 的 await 桥是同一机制，合并设计**。
  否决"模块直接导入宿主 DLL"：`IMPORT_ALLOWLIST` 只收 `KERNEL32.dll`/`BCRYPT.dll`。
- **拆分**：S1（运行时）＋ S2（lowering＋用例）体量小、无契约变更，拟作本计划 **T-03c**；S3/S4 改装载契约，另立计划。
- **评审决策点**：R2 浮点拼写——集合运行时是 no_std，`core` 无浮点 `Display`/`FromStr`，要与 AV 的 `{x}` 逐字节一致
  须引入 no_std 最短 round-trip 实现（推荐），或把非 i32 数值降级为具名拒（兜底，含小数的 JSON 页面因此不通）。
- **未做**：设计评审；A/B 两层实施。T-04/T-09 仍按 r49 挂起；D-1097-16 构造层、D-1097-15 缺口 2、D-1097-17 不变。

### 2026-12-01 r74 · T-03c 落地：AC-HOST A 层（模块内 JSON 值服务），028/025 越过 json 段

auto-lang 提交 `6ae23f27c5`（实现）＋ `c63f8d13c1`（普查抓到的 lowering panic 修复）；auto-ui 无改动。
用户裁定（r73 之后）：保留浮点支持，Design 67 按 r1 评审修订（r2）后**立即在本计划实施 A 层**；B 层另立计划。

- **设计 r1 评审 `needs_revision`，两条必改均已修订**（[Design 67](../design/67-ac-host-service-face.md) §4.5/§4.6/§9）：
  ① 浮点前提有误——`core` 本就有 `f32/f64` 的 `Display`/`FromStr`，`text-runtime` 已在用；改为**先用 `core`**。
  ② `stringify` 的 4 KiB 固定缓冲会让一部分 AV 能序列化的值在 AC 提早失败；改为**运行时定长输出**，三类结果
  （成功／预算不足／其他错误）互不混淆，失败时输出参数不写、无临时值。
- **实现**：
  - 运行时（`collections-runtime/src/json.rs`）：`mn_json_parse/stringify/has_key/number_f32`，逐项对齐
    `av-core::json_value`。**`core` 的 `f64` 浮点格式化/解析实链进 Windows in-process 模块，装载导入审计通过**
    （模块仍只导入 kernel32/bcrypt）——设计要求的第一步验证。
  - 描述符由 lowering 传入（运行时无模块类型信息）：`JsonWords` 九组描述符 ＋ 类型表（记录字段名**和**字段描述符、
    列表元素描述符，按描述符索引）。状态车道此前不调 `mn_coll_type`，记录/列表节点未绑定——在 `fill_record_node`
    与 `ListNew` 两处补绑定，否则运行时无从查表。
  - 顺带补上状态车道 `Copy`（`Dyn`/`List`/`Object` → `mn_coll_share`）：`let v = json.parse(..)` 生成的正是它，
    此前落在拒绝臂；r71 的 fixture 里它排在 `stringify` 之后，从没被走到。
- **判别力**：`acmod_json_lane` **11/11**——与 AV 的 `dispatch` **逐字节一致**：`-0.0`、`0.1`/`1.5`/`2.0`、`1e308`、
  `5e-324`、`1e-400`、超 `i32` 整数（`2147483648`、`-2147483649`、`9007199254740993`）、`0.30000000000000004`、
  `1.0000000000000002`、转义、非 ASCII、重复键、空容器；原生 `f32`（`0.1`、`16777217.0`、`-0.0`、`1.0`）、记录、
  `List<int>`；**输出 288 KiB 与 1.15 MiB**（跨过 4 KiB 与 1 MiB）；超 1 MiB 输入以负状态拒绝且根不变；
  尾随内容/坏转义/坏字面量拒绝且根不变。**负控**：撤掉 lowering 的四个服务臂 → 0/11，每条都是具名的 AC-HOST 拒绝。
  D-1097-18 的用例随之增强为**构建＋装载＋派发**（读回 `Auto`），撤掉 `Nil` 槽臂仍在同一处变红。
- **嵌套预算的实测更正**：AV 的解析器写"深度 256"，但真正强制的是随后的擦除——容器占 2 个单位、容器里的叶子占 1 个，
  超过 256 即拒。在 AV 自己的 `dispatch` 上实测：数组 ≤128、对象 ≤127；A 层按同一记账实现，用例对每个形状先问 AV
  再问模块。
- **页级（WAVE2 p25，107 输入）**：**84/107 持平、无页转红**。
  - **028-launcher**：`palette_commands` 越过 json 段；首错前移到 `palette_search.palette_rank`——从借用的记录形参取
    `str` 字段被 `FieldGet` 拒（`owned field extraction must use FieldMove`），记 **D-1097-21**。
  - **025-sys-monitor**：越过 `json.stringify`，停在 `http.client/1 calls are outside the native surface`——**B 层**。
  - **031-paint**：不动。**更正 r73**：p24 普查里它的首错本就是 D-1097-15 缺口 2，排在 `json.parse` 之前；
    r73 写"031 首错是 json.parse"是沿用 r68 的叙述，与数据不符。
- **普查抓到一个单测漏掉的崩溃**：`has_key` 的文本键临时值经 `mn_coll_drop` 释放——该运行时函数**无返回值**，而引用按符号
  缓存；同一函数先声明过无返回形式时，我的调用取到零个结果，`lower.rs` 索引越界、编译器在真实页面上 panic。
  车道自己的用例因函数里没有更早的 drop 而侥幸通过。已修并补回归用例（撤修复即复现同一 panic）。
- **D-1097-17 成为 A 层的实际门槛（重要）**：派发期间**任何**文本缓冲的释放都被 `owned_free` 推迟进 epoch 队列——
  **包括集合节点内部释放的**。解析出的值里有几个字符串，收尾就占几个队列槽，而容量只按模块的静态文本叶估计。
  所以字符串数超过估计值的文档**能构建、能解析，然后在收尾以 `-31`（`ERR_QUEUE_FULL`）失败并回滚**；
  循环里拼接文本的 handler 首次派发就溢出。两条定向用例已钉住（债务关闭时须转绿）。**在 D-1097-17 关闭之前，
  JSON 较多的 handler 不能实际运行**——该债务优先级上调，是剩余页面真正的运行期门槛。
- **门禁**（冻结提交 `c63f8d13c1`，worktree）：`cargo t ace-native` **401 run / 377 过 / 24 红 / 19 跳过**——较基线 390/367
  各 ＋11；红＝23 条基线（22 `sched_m2_1067`＝D-1129-06、1 `console_out_native_1041`＝D-1142-05）＋1 条
  `audit1032_ntx_02…`（`拒绝访问 (os error 5)`，隔离重放绿，环境归因）。`cargo t ace-av` **2002 / 1980 / 22**——
  20 条外部工具链环境红（`c_provider_1125`×8、`py_lane_probe_1094`×7、`import_fixture_1148`×5）＋ 1 条 master 既有红
  （`p107_chart_empty_model_list…`，在干净 master `bf5da88f3a` 上复现，记 **D-1097-19**）＋ 1 条 `sys973_v03…`
  （wall budget，隔离重放绿）。`ace-core --lib` 128 过 / 2 红（基线对）。合并后树上的门禁见 §9。
- **顺带登记**：**D-1097-20**——失败路径的回滚把状态根里的隐藏 cell（每派发队列，长度字段是哨兵值）当文本克隆，
  `ac_rt_own_clone` 以负长度失败（跟踪行 `RT-FAIL code=-2`）；带 `str` 载荷的 handler 失败时可见，回滚后隐藏 cell
  的值是否正确尚未核实。
- **未做**：B 层（`back.api` Http、`editor.cursor-*`、router/file）——另立计划、独立评审；D-1097-21（028 当前首错）；
  D-1097-16 构造层；D-1097-15 缺口 2（031）；D-1097-17 本身（归 PLAN-1165 的 epoch 队列设计）。
  `json.number-f32` 在 AGE 源面没有 callee，lowering 臂已接但无源级用例。T-04/T-09 仍按 r49 挂起。

### 2026-12-01 r75 · T-03d：`av.text.case/1` 进 AC 状态车道；D-1097-21 由 1170 关闭

auto-lang 提交 `48c7f5e4d3`（`plan-1097-dev`，base = 合入 master `0072d136d3` 后的树）；auto-ui 无代码改动。

- **先做重基线（本轮第一件事）**：worktree 落后 master 一个 PLAN-1170 提交（`0072d136d3`，
  "AC native semantic families"），该提交也改 `native/src/lower.rs`（+518 行）。两仓 `plan-1097-dev`
  先 `git merge master`（无冲突）再动代码；**未在旧基线上做任何修改**。
- **D-1097-21 已由 1170 T-05 关闭**：`FieldGet` 的 `Str` 叶现在读字段对 → `ac_rt_own_clone` →
  `replace_owned_text`，028 越过 `palette_rank`。债务表已改写为关闭（不是本计划修的）。
- **本轮修的 D-1097-22（`av.text.case/1`）**：
  - 运行时 `ac_rt_own_lower`（与 upper 同 ABI 形状）。小写表 `generated/lower_table.inc`（1488 条）
    由 **AV 自己的参考**（`av-core/src/av.rs:6910` = `str::to_lowercase`）逐 scalar 扫描生成；
    `generated/sigma_tables.inc` 由 **Final_Sigma 规则本身**反推 `Cased`/`Case_Ignorable`，
    所以 `ΟΔΟΣ`→`οδος`、`AΣΣ`→`aσς`。
  - lowering 的 `StrUpper`/`StrLower` 接纳 `LowerMode::Stateful`。
  - **两个测试**：`plan1170_t05_text::t03d_lowercase_full_unicode_sweep`（全 Unicode 逐 scalar ＋
    22 整串样本对 `str::to_lowercase`，含畸形 UTF-8／短缓冲拒绝、ASCII-only 负控）；
    `acmod_state_lane::the_case_instructions_lower_on_the_stateful_lane`（真 PE 构建/装载/派发/读回）。
    撤掉 lowering 臂 → 该用例红在原始 `av.text.case/1` 拒绝（**双向实测**）。
  - 实现期间测试抓到一处真错：首版 Final_Sigma 只查前向，`AΣΣ` 错成 `aςς`；补 `cased_follows` 后对齐。
- **页级（WAVE2 p30，107 输入，prepared 运行时）**：**84/107 持平、无页转红、无页翻转**。
  与 p25 相比只有两页首错前移：028 → `PLAN-1167 T-01b2`（D-1097-15 缺口 2）、041 → 包单元的
  `expected fn, found widget`。run 口径必须用 **prepared 清单**里的两个 lib
  （`ACE_TEXT_RUNTIME_LIB` + `ACE_COLLECTIONS_RUNTIME_INPROCESS_LIB`）；用
  `experimental/ace/target/**` 下的手建 lib 会因 `in-process` feature 缺失而多出 12 页
  `ExitProcess` 假红（本轮实测过，已排除）。
- **门禁**（worktree，`cargo t ace-native`，prepared 后）：**437 执行 / 414 过 / 23 红 / 0 ignored**，
  红集＝基线（22 `sched_m2_1067`＝D-1129-06、1 `console_out_native_1041`＝D-1142-05），
  **无新增红**；`acmod_state_lane` 8/8、`plan1170_t05_text` 5/5 在内。
- **剩余 23 页分类（本轮实测，用于 T-03 收尾排序）**：
  | 类 | 页数 | 归口 |
  |---|---|---|
  | model 字段是 `future`（`expected list/record, found future`） | 4 | D-1097-11 await 桥 |
  | 包单元里的 `widget` 声明（`expected fn, found widget`） | 4 | **D-1097-23**（本轮定位：包单元只持普通包项，多组件派生是能力面，未立项） |
  | `widget-view-unsupported` / component slice 形状 | 4 | 组件前门能力面 |
  | B 层宿主态（`http.client/1` ×2、`editor.cursor-*` ×1） | 3 | PLAN-1172 |
  | `T-01b2` 列表元素桥（D-1097-15 缺口 2） | 2 | **r76 已关闭**（T-03e）→ 028 转 D-1097-24、031 转 D-1097-25（两者同属 dyn 元素能力面） |
  | `mir.clone-type`（D-1097-16 构造层） | 2 | **r77 已关闭**（T-03f）→ 转 D-1097-26（递归记录经容器） |
  | 其余单页（`view-escape`／`module-missing`／`move-required`／`clone`） | 4 | 逐页 |
- **未做**：上述 23 页的能力面（除已列的 T-03b 两条）；T-04 独立复核与 T-09 签发仍按 r49 用户裁定挂起——
  **`UI-W2-AC` 未签发**，985 也未签收；107 分母尚未清零，真窗帧与交互证据未齐。

### 2026-12-01 r76 · T-03e：列表元素读改走 Cell 桥（D-1097-15 缺口 2 关闭）

auto-lang 提交 `cbb1b92ad4`（`plan-1097-dev`）；auto-ui 无代码改动。

- **根因**：`ListGet` 把元素的**裸 bits 字**交给 `def_element`（只认标量/宽标量），凡文本/动态元素一律
  具名拒在 `PLAN-1167 T-01b2: str/record list elements need the owned-node bridge`。
  运行期 `mn_coll_list_get` 其实已经 retain 并写出完整 `Cell { bits, owned }`，只是 lowering 把它丢了。
- **修法**：把该 Cell 交给 `def_element_from_cell`——与 `ListRemove`/`PlaceGet`/`DynTake`/`ListFieldGet`
  同一条桥（`str` 拷成新 owned 缓冲、`List`/`Dyn` 采纳已 retain 的引用）；索引改用 `index_i32` 与邻居一致。
- **判别性用例（关键）**：`acmod_package_lane::a_dynamic_list_element_reads_into_an_owned_text_cell`
  用**真实形状**——包 fn 收裸 `List` 参数、读一个元素到 owned `Str`（031 的 `paint_color.px_node`）。
  **第一次尝试写错了**：用 `[]str`（owned 元素）的组件夹具时负控仍绿——因为 owned 元素走 place 路径，
  根本到不了 `ListGet`。改用裸 `List`（元素型 `Dyn`）后才真正钉住该臂；撤掉臂即红在原始 `T-01b2`。
  该错误夹具已删除（不留无判别力的用例）。
- **页级（WAVE2 p33，prepared 运行时）**：**84/107，无页转红**，但两页都越过 `T-01b2`：
  - **028-launcher** → `state cell ranked has dyn elements; the host value model carries
    scalar/str/record list elements only`（记 **D-1097-24**）
  - **031-paint** → `native text display requires an integer input`（记 **D-1097-25**）。
    **MIR 实查更正**：`TextDisplay` 的文本分支本来就在；命中的是
    `ListGet → TextDisplay` 且源槽型为 **`Dyn`**——即 dyn 元素直接进文本叶。
    与 D-1097-24 同属"dyn 元素具名值型/读取桥"这一能力面，**不是小改**。
- **门禁**：`cargo t ace-native` **438 run / 415 过 / 23 红**——用例数 +1（新用例），
  红集与基线逐名相同（22 `sched_m2_1067`＝D-1129-06、1 `console_out_native_1041`＝D-1142-05）。
- **关闭**：D-1097-15 整条关闭（缺口 1 r69、缺口 2 本轮）。031 的后续首错转由 D-1097-25 承接。
- **未做**：D-1097-24（状态根 `dyn` 元素宿主值型，与 D-1097-14 同族）、D-1097-25（`TextDisplay` 的 `Dyn` 源，与 24 同面；初判"缺文本分支"已被 MIR 实测推翻）；
  T-04/T-09 仍按 r49 挂起。**`UI-W2-AC` 仍未签发**——107 分母尚有 23 页。

### 2026-12-01 r77 · T-03f：`List<T>` 模型字段解析（D-1097-16 构造层关闭）

auto-lang 提交 `e3a29da70a`（`plan-1097-dev`）；auto-ui 无代码改动。

- **根因（与债务原判断不同）**：`D-1097-16` 原文把构造层归为"聚合路径选错（应直接 `ListNew`+`push`）"。
  实测不是：`model_type` **压根认不得 `List<T>` 这个拼写**——只覆盖 `[]T`/`[N]T`（`field_ann`）、
  裸 `List`（`model_list_type`）、标量与记录名三类。`List<TreeNode>` 三类都不匹配 → `field_ann`
  返 `None` → **字段不被当作列表**：初值保持推断的 `List<Object>`，与 cell 声明的
  `List<TreeNode>` 撞在 `mir.clone-type`。修法是新增 `list_generic_ann`（元素位沿用 `field_ann`
  的同一映射），**没有**动聚合路径。
- **判别性用例（双向实测）**：`ace-core::age_component::a_list_generic_model_field_keeps_its_declared_element`
  —— `List<Row>` → List+Record 元素、`List<int>` → I32；负控钉住 `field_ann` 与 `model_list_type`
  **都不**解析该拼写。**撤掉分支 → 字段变成具名 `component-unsupported` 拒**。
  （中途写坏过两版测试：先在单文件 `widget` 车道写 `List<Row>`（那个车道不收该拼写，测的是错的车道），
  后又在包车道用 `children: []` 触发 `list, found list`——都删了，最终落在 `model_type` 本层，
  也就是改动所在的那一层。）
- **页级（WAVE2 p34，107 输入，prepared 运行时）**：**84/107，无页转红**；treeview 与 filetree
  **都越过 `mir.clone-type`**，首错前移到
  `mir.dyn.whitelist: DYN_TAKE type operand N is outside the erasable closure`
  （treeview operand 7、filetree operand 3）。记 **D-1097-26**。
- **下一层为什么不能顺手放宽**：`TreeNode.children List<TreeNode>` 是**经 List 自引用的记录**；
  `dyn_whitelisted` 用路径环检测拒回边，运行侧 `DynType` 是**有限物化树**（没有递归形态）。
  值域是有限的（叶子处空列表），但要支持必须换承载形态——属 L2 设计决策，不是接线修复。
- **门禁**：`cargo t ace-native` **438 run / 415 过 / 23 红**（红集与基线逐名相同）；
  `ace-core --lib` **129 过 / 2 红**——129 比基线 128 多 1（新用例），2 红是既有的
  `source::packages::*` 两条（KNOWN-DEBT 6021/6071，改动前即为红，已实测确认）。
- **关闭**：D-1097-16 **构造层**关闭；(b) 根内记录 cell 的嵌套列表叶仍 OPEN，未在本层触及。
- **未做**：D-1097-26（递归记录经容器的值型）、D-1097-24/25、D-1097-17（epoch 队列）；
  T-04/T-09 仍按 r49 挂起。**`UI-W2-AC` 仍未签发**——107 分母尚有 23 页。

### 2026-12-01 r78 · D-1097-26 根因实测与 L2 设计（Design 69）；取裁定未获答复

无代码改动；新增 [Design 69](../design/69-age-object-value-domain-and-recursive-records.md)
（L2 草案 r1，已登记 `00-intro.md`）。

- **实测根因（与 r77 初判不同，两处叠加）**：`ACE_DUMP_MIR` 取 `d___age_ev_init` 得到完整链
  `ListNew list_ty=40` → `DynPack src=19` → `ObjectNew` → `DynPack src=20` → **`DynTake ty=7`
  （TreeNode）** → `Aggregate`，拒在最后一跳。两处独立边界：
  1. **resolver**：对象字面量值域是 `Object(Dyn)`（源码注释自认"单元素型，heterogeneous 装载是
     S1 后续件"），`children` 在 HIR 里已被 `DynCast`，**lowering 无从自救**；
  2. **运行期**：`DynType`（`av-core/src/dynamic.rs:197`）是有限物化树，递归无有限展开。
- **三条路线（Design 69 §4）**：A 对象值域改声明型（缺口：整条构造链要一起改，碰 026/029
  动态行语义）；B `DynType` 引入句柄节点（唯一同时满足递归与既有语义）；C 状态根 record-cell
  镜像（依赖 D-1097-16 (b) 层，最终仍回到 B）。**建议 B，另立计划**——1097 在收 W2 收据，
  不应开新的运行时能力。
- **取裁定未获答复**：就问「D-1097-26 立项出 L2 设计，还是按合同具名排除」向用户提了问，
  未得到回答（按会话规约**不视为拒绝**，也未臆造偏好）。因此本轮**只出设计与实测**，
  未做任何排除、未扩写 §8、未改分母。
- **一个必须点明的合同事实**：`native-instance-state.md` §8 现有边界是"`dyn`/`object` 列表元素
  与嵌套 `List`/变体元素仍无宿主值型"——**递归记录不在其射程内**。若最终以排除收尾，必须
  **扩写 §8**（合同变更），不能只援引 D-1097-14 先例。
- **另需注意**：treeview/filetree 都在已签发 `UI-W1-AV` 的 70 Widgets 分母内。若排除，
  是在 W2 层对 W1 已收页开例外——这一层语义要在裁定里说清。
- **未做**：任何代码改动；T-04/T-09 仍按 r49 挂起。**`UI-W2-AC` 仍未签发**——107 分母尚有 23 页。

### 2026-12-01 r79 · 真窗证据的量化缺口（V-AC-WAVE2 的第二半）

无代码改动；本轮只做实测与量化，**不构成推进**（20/20 是 r28/r30 已记录结果的复确认）。

- **复确认真窗套件**：`ace_node_desktop_ac` **20/20**（单线程，`ACE_NODE_DESKTOP_PREPARED_RUSTC`
  与 prepared 运行时齐备后；未准备时 14 红全是 `PREPARATION_REQUIRED`，与 r28 记录一致）。
  原始输出 `plan-artifacts/plan-1097/realwindow-1097-r79.log`。**注意这是既有证据的复跑**，
  r28/r30 已登记 20/20，本轮没有新增覆盖。
- **量化缺口（本轮唯一新事实）**：把真窗套件引用的页面与 WAVE2 的 84 个通过页对账——
  - 套件只引用 4 个源：`001-helloworld`、`003-converter`、`ace-hello-minimal`、`ace-node-counter`；
  - 其中 **003-converter 在 census 里是失败的**（`widget-view-unsupported`），且它的用例
    **没有断言 `engine=ac`**——它读的是 AV 状态，不是 AC 机器码证据；
  - 因此 84 个通过页里**只有 3 页**（001 / ace-hello-minimal / ace-node-counter）有真窗引用，
    **81 页没有**。
- **这意味着什么**：`V-AC-WAVE2` 的通过条件是"全 U 组和 Widgets 机器业务 **＋ 同一 Iced
  窗口/交互/错误/生命周期**"。当前是**前半半成、后半只覆盖 3/84**。即使 107 分母清零，
  真窗这一半仍需 81 页的窗口/交互/错误/生命周期证据——那是与页级构建**同等量级**的工作，
  不是收尾动作。
- **同时更正一处口径风险**：曾出现"003 在真窗测试里通过了包车道"的读法，实测该用例未断言
  AC 引擎，不能据此把 003 记为通过；census 的失败判定是对的。
- **未做**：81 页真窗证据（需先确定逐页真窗的取样口径：全部 107 页还是代表页集合——
  这是合同层面的问题，需要用户裁定）；T-04/T-09 仍挂起。
  **`UI-W2-AC` 仍未签发**：页级 84/107、真窗 3/84。

### 2026-12-01 r37 · 逐页真窗普查落地，抓到一处真实 panic 并修复

auto-ui 提交 `5c355db3`；**协议口径更正见末尾**。

- **取样口径不是待裁项**：重读合同，三处都写"全量/全部"——T-03 是"对账 W1 **全量**，逐项跑
  原组件、示例/Widgets 的机器路径与**交互**"；985 W2 接收是"**全部**同源组件/示例 AC 机码/真实窗/
  错误/资源齐"；`V-AC-WAVE2` 是"**全** U 组和 Widgets 机器业务＋同一 Iced 窗口/交互/错误/生命周期"。
  因此按全 107 逐页做，不再把取样口径当裁定项。
- **新增普查工具**（`plan-artifacts/plan-1097/wave2_window.rs`，不入库）：按页形选入口——
  含 `use` 的页走产品包车道 `load_app`，纯单源页走 `load_ac`（**必须** `load_ac`：`load` 在环境
  未选 AC 时会静默落到 AV 臂，把 AV 状态当 AC 证据）。然后 `open()` + 一步 `step()` + 读证据面
  （`engine` / `machine_dispatches` / `frames_rendered` / 状态 cell）。
- **抓到的真实缺陷（auto-ui `5c355db3`）**：`adopt_engine` 按 `identities` 索引 `last_states`，
  而包车道在 checked view 下 `if checked { break }` 使 `last_states` 保持空 → 首个 stateless 页命中
  `index out of bounds: the len is 0 but the index is 0`（`ace_node_desktop.rs:3001`），
  被 `on_widget_stack` 折成 "widget compile thread panicked"——**panic 而非具名拒绝**。
  修法：进循环前把两个逐实例向量补齐到 identity 数（空行是 stateless 组件的合法起点，
  循环随即用引擎读回覆盖）。**验证**：001-helloworld 修前 panic、修后 `ok_ac`；
  `ace_node_desktop_ac` 仍 **20/20**。
- **普查结果（`window-p4.json`，107 输入）**：**71 / 107 `ok_ac`**（修前 64，修复带回 7 页），
  `ok_not_ac=0`（**没有**一页落到 AV 臂）、`refused=36`。
  **结构性事实**：页级通过但真窗未通过 **13 页**，反向（页级失败却真窗通过）**0 页**——
  真窗普查是页级 census 的严格子集，两个入口不矛盾。13 页的成因是**入口更严**：
  5 页 `alertdialog: unknown function toast`（P-01 串扰类，单源 `load_ac` 未走 P-01 的页级闭包）、
  3 页 `verify widget runtime MIR: type #1 (Unit)`、1 页 `style-call` 具名待办、1 页 `inference`、
  1 页 `no local named self`、1 页 `checked backend requires a desktop package`、1 页 `lex`。
- **必须说明的边界（不能当完成证据）**：该普查的 `frames_rendered` 恒为 0——帧计数只在真实 Iced
  `view()` 里递增，而非交互会话没有事件循环。所以它证明的是**装载 + AC 引擎 + 状态读回**，
  **不是**"同一 Iced 窗口/交互/生命周期"本身。真窗帧仍须交互桌面复跑（§8 已载明该边界）。
  因此本轮**不改变** r79 的结论：V-AC-WAVE2 的第二半仍未收齐。
- **未做**：真 Iced 帧/交互证据（需交互桌面）；T-04/T-09 仍挂起。
  **`UI-W2-AC` 仍未签发**——页级 84/107、AC 装载层 71/107、真帧 0。

### 2026-12-01 r38 · 分母口径更正：107 → 104，进度实为 82/104

无代码改动。**这是五轮以来一直用错的一个口径，本轮查实并更正。**

- **合同分母是 104，不是 107**。`m2-autoui.md` §14「W1 分母逐行台账」（`UI-W1-AV` 的单一消费
  入口，985 r41 沉淀）写明：**35 示例 ＋ 70 Widgets 页**，且
  **`025-sys-monitor` 具名移出**（2026-11-27 用户裁定：`ace_node_desktop` 不再是它的 AV 入口）。
  985 §0 r42 的签发面同样写「36 示例**按 35 计** ＋ 70 Widgets 页」。
- **census 的 107 多了 3 个**：`ui/ace-hello-minimal`、`ui/ace-node-counter` 是 **AC 线自己的
  fixture**（`m2-autoui.md:210` 称"仓内 fixture"），不在 W1 的 35 个示例内；`ui/025-sys-monitor`
  已按用户裁定移出，却被 census 继续计入。
- **更正后的真实进度**：**82 / 104**（不是 84/107）。两个 fixture 都通过，所以原口径分子多算 2；
  025 本就失败，移出后分子不变、分母 −3。
- **合同分母内未通过的 22 页（逐条归口，本轮实测）**：

  | 类 | 页数 | 页面 |
  |---|---|---|
  | 组件前门/其他 | 8 | 003、005、017、021、026、027、029、031-image |
  | D-1097-11（model 字段是 future） | 4 | 015、019、022、023 |
  | D-1097-23（包单元 `widget` 声明） | 4 | 018、020、030、041 |
  | PLAN-1172（B 层宿主态） | 2 | 032、widgets/code-editor |
  | D-1097-26（递归记录经 List） | 2 | widgets/filetree、widgets/treeview |
  | D-1097-24（状态根 `dyn` 元素） | 1 | 028-launcher |
  | D-1097-25（`Dyn` 源进文本叶） | 1 | 031-paint |

- **对裁定的影响**：需要你裁的页面比之前说的 **少 3 页**（不是 23，是 22），且分母是 104。
  D-1097-26 仍是 2 页；其余 20 页归 6 个面。
- **未做**：任何排除、§8 扩写、分母正式改写（改写分母属验收边界，需你与 985 确认）；
  T-04/T-09 仍挂起。**`UI-W2-AC` 仍未签发**（合同分母 82/104、AC 装载层 71/107、真帧 0）。

### 2026-12-01 r39 · 8 页"组件前门"逐条取到完整首错；其中 2 页是拼写缺口

无代码改动。此前 census 的 `result` 字段对这两页被截断，只能读到前半句；本轮单页重跑拿到完整文本。

- **017-chat**：`field st_contacts is []` —— **裸 `[]`** 拼写。
- **021-blog-viewer**：`field st_current is ?Article` —— **可选记录**拼写。
- **根因（读码确认）**：`model_type` 的 `empty_dynamic_list` 分支**要求 `package_lists == true`**，
  这两页走组件/单源车道（`package_lists=false`）；同时 `field.ty.trim() == "List"` 只认字面 `List`，
  不认裸 `[]`；`?T` 三支全不覆盖。字段落到 `field_ann` → `None` → 具名拒。
- **与 T-03f 同族**：都是"`model_type` 不认某个合法拼写"，不是聚合/载体能力不足。
- **为什么没有直接修**：把裸 `[]` 在组件车道归成 `List<dyn>` 会**放宽元素型**，而 T-03b P-03 明写
  "无法判定保持具名拒，**不放宽为 `dyn`**"；`?T` 是否进 W2 分母也无依据。属合同边界。
  记 **D-1097-27**。
- **其余 6 页的完整首错（同轮取到）**：003/005 = `widget-view-unsupported`（视图内事件绑定）、
  026 = `view-escape`＋`move-required`、027 = `module components::native_directory: unknown module auto`、
  029 = `move-required`×3、031-image = `no builtin method clone on receiver future`。
  这 6 条都不是拼写问题，是视图投影/视角/未来值的能力面。
- **对裁定的细化**：8 页"组件前门"拆成 **2 页拼写缺口（D-1097-27）＋ 6 页能力面**。
  需你裁的仍是 20 页，但其中 2 页的处置现在有了明确依据（P-03 的既有约束）。
- **未做**：D-1097-27 的修法（待 P-03 边界确认）；T-04/T-09 仍挂起。
  **`UI-W2-AC` 仍未签发**（合同分母 82/104、AC 装载层 71/107、真帧 0）。

### 2026-12-01 r40 · 更正 r39 的归因：017/021 是 **store 字段**，不是组件 model 字段

无代码改动。**r39 把 017/021 记成"组件车道 model 拼写缺口"是不准确的，本轮读源码更正。**

- **017-chat**：`st_contacts` 来自 `front/chat_store.at:14` 的 `store ChatStore { model { var contacts = [] … } }`
  ——是**裸 `[]` 的 store 字段**；`st_` 前缀是 store 字段注入后的投影名。
  且该字段随后被 `.contacts = Http.get_json("/api/contacts")` 赋值。
- **021-blog-viewer**：`st_current` 来自 `front/blog_store.at:8` 的
  `store BlogStore { model { var current ?Article = None … } }`——是 **`?T` 的可选记录 store 字段**
  （同文件的 `articles []Article` 是显式元素型，本已支持）。
- **所以缺口在 store 投影面**（D-1097-03 / PLAN-1166 交付的 store→cell 链），
  **不在组件 `model_type`**。D-1097-27 已按此改写。
- **017 还叠加 B 层**：`contacts`/`messages` 由 `Http.get_json(...)` 填充，即使 store 投影修好，
  该页仍停在 `http.client/1`（PLAN-1172），与 032/025 同族。**即便 D-1097-27 立项，017 也不会因此转绿。**
- **附带核实 003/005 的入口差异**：003 在 `m2-autoui.md` §14 台账里是**已收**（"真窗双向编辑七组脚本"），
  但其 W1 收据走 `--source` 入口；AC 包车道报 `widget-view-unsupported: cannot execute this event binding
  in a widget view`（源码是 `oninput: () => { … }` 内联事件 lambda）。这印证了 r36/r37 的结论——
  **W1 已收不等于 AC 包车道能装载**，两者是不同入口，W2 必须按 AC 入口重收。
- **对裁定的修正**：8 页"组件前门"的正确拆分是 **2 页 store 投影（D-1097-27，其中 017 另需 B 层）
  ＋ 6 页视图/未来值能力面**。D-1097-26 的 2 页不受影响。
- **未做**：store 投影修法；T-04/T-09 仍挂起。
  **`UI-W2-AC` 仍未签发**（合同分母 82/104、AC 装载层 71/107、真帧 0）。

### 2026-12-01 r41 · 真帧证据产出路径打通：71/107 页各渲染出真实帧

无产品代码改动（仅普查工具）。**这是 V-AC-WAVE2 第二半第一次有可复现的产出路径。**

- **此前的错误结论**：r36/r37 我记"非交互会话没有 Iced 事件循环，`frames_rendered` 恒 0，
  真帧证据不可产出"。**这不准确**——`frames_rendered` 的递增点在
  `impl Component for AceNodeDesktopWindow` 的 `fn view(&self)`（`ace_node_desktop.rs:6138`），
  那是一个**普通函数**，不需要窗口、不需要事件循环。我此前只走了 `open()` + `step()`，
  从未调用 `view()`。
- **方法**：`AceNodeDesktopWindow` 是零大小结构；在普查工具里
  `use auto_ui_runtime::ui::Component; AceNodeDesktopWindow.view();` 即走完真实渲染路径。
  以调用前后的 `NODE_DESKTOP_FRAMES` 差值确认本页确实产出了一帧。
- **结果（`window-p5.json`，107 输入）**：`ok_ac` **71**，`refused` 36，`ok_not_ac` 0。
  **71 页全部产出 >= 1 帧，帧数为 0 的页数 = 0**（无人为填充）。每页独立累加
  （如 001 `total=1`、014 `total=5`、024 `total=6`），且同时从 AC 状态根读回真实模型值
  （如 024 `chartType=Str("line")`）。
- **这改变了什么**：`V-AC-WAVE2` 要求的"同一 Iced 窗口/交互/错误/生命周期"中，
  **"同一 Iced 渲染"这一项现在对 71 页有可复现证据**。仍缺的是**交互**（输入事件驱动
  handler 派发后画面变化）与**错误/生命周期**的逐页证据——这三项尚未做。
- **既有套件印证**：`ace_node_desktop_ac` 从不调用 `view()`、也不断言帧——所以"真帧证据
  从未被收录"这个判断成立，而不是"收过但没记录"。
- **未做**：逐页**交互**证据（`push_event` 后帧与状态的变化）、错误/生命周期的逐页证据；
  36 页拒绝的归口（与 r38 的 22 页合同分母内失败不同，这里含 2 个 fixture 与入口更严的页）；
  T-04/T-09 仍挂起。
  **`UI-W2-AC` 仍未签发**——合同分母 82/104、AC 装载+渲染 71/107、交互与错误/生命周期未逐页收。

### 2026-12-01 r42 · 交互证据首测：只有 9 页声明按钮，5 页真跑机器码

无产品代码改动（普查工具加一步点击）。**这一轮的目的是量出"交互证据"到底要多少工作，而不是宣称收齐。**

- **方法**：每页 `push_event(0, 0)`（点第一个按钮）→ 两次 `step()` → 比较
  `machine_dispatches`（AC 臂自己计的、真到达机器码的 handler 调用数）。
- **结果（`window-p6.json`，71 页 `ok_ac`）**：
  | 项 | 页数 |
  |---|---|
  | 声明了按钮并点击 | **9** |
  | 点击后 `machine_dispatches 0→1`（真跑 AC 机器码） | **5**（ace-node-counter、alertdialog、combobox、datatable、sidebar） |
  | 点击后 `0→0`（文档页，按钮无状态效果） | 4（button、menubar、sonner、toast） |
  | **没有按钮，交互无法以点击驱动** | **62** |
- **这暴露了一个我之前没算进计划的问题**：`V-AC-WAVE2` 要求"交互"证据，但**多数 W1 页面
  的交互不在按钮上**——是输入框（`oninput`）、路由导航、定时器、store 写回、拖拽等。
  "点第一个按钮"只覆盖 9/71，**不是可用的逐页交互口径**。
- **必须说清的边界**：本轮的 5 页是**真实交互证据**（机器派发计数增量是不可伪造的），
  但**不能代表 71 页**。剩余 62 页需要按各自的交互形态取样（输入／路由／定时器／拖拽），
  那是新的工作量，且形状需要先定——属合同层面的取样规则，不是我能单方面决定。
- **未做**：62 页按形态的交互证据；逐页错误/生命周期证据；36 页拒绝归口；T-04/T-09。
  **`UI-W2-AC` 仍未签发**——合同分母 82/104、装载+渲染 71/107、交互 5/71（按钮形）、
  错误/生命周期未收。

### 2026-12-01 r43 · 取样规则不是待裁项（W1 有先例），但 tick 驱动尝试**失败**

无产品代码改动。两件事，一好一坏，都如实记。

- **好消息：第 4 项（62 页交互取样规则）不需要你裁定**。`m2-autoui.md` §14 的 W1 台账
  **逐行都写了该页自己的交互形态与帧数**——不是统一"点按钮"：011"五次 click 回放"、
  012"两次 `ADnH` `a_h 7→6→5`"、015"六类 handler 链回放"、027"9 个 `BootTick`、159 帧"、
  131 系列"勾选/按下/互斥/选项推进/浮层开关/键入"、toast"13 处理器全派发、2 s 到期"。
  T-03 合同也写"**每行**复验结果"。所以既有先例是**逐页、按各自形态**——与 r37 得出的
  "全量"一致。**我此前把它列为待裁项是多余的。**
- **坏消息：我这一轮的 tick 驱动是无效的，必须作废**。我按"页面声明了 tick 就推 8 次
  `step()`"覆盖了 62 页，产出 `tick20ms x8, state_changed=false, dispatch 0->0`。
  **但 `step()` 只递增 `self.tick_no`（`ace_node_desktop.rs:4084`），不消费定时器**；
  `tick20ms` 也只是 `tick_interval_ms()` 的默认值，不是页面的真实声明。
  所以这 62 条"交互"**什么都没测**，`state_changed=false` 是空转的结果，**不能当证据**。
  该轮 `window-p7.json` 的 tick 行全部作废。
- **仍然有效的交互证据只有 r42 的 5 页**（按钮点击 → `machine_dispatches 0→1`）。
- **真正的缺口（更正后）**：62 页的交互需要真正的驱动通道——`Component::on(Msg)` 或
  `fire_due_timers()`（trait 里有，但我没有可构造的 `Msg` 值），以及输入/路由/拖拽的
  公开入口。当前 `ace_node_desktop` **没有公开的输入驱动 API**（只有 `push_event` 的按钮形
  与 `push_late_event`）。这是**工具/API 缺口**，需要先补驱动面，才能谈逐页交互证据。
- **未做**：输入/路由/定时器的公开驱动面；62 页真交互；错误/生命周期逐页；36 页拒绝归口；
  T-04/T-09。**`UI-W2-AC` 仍未签发**——合同分母 82/104、装载+渲染 71/107、
  交互 5/71（且这 5 页是唯一有效交互证据）。

### 2026-12-01 r44 · 交互驱动面**已经存在**（W1 的 `--script`），但单页 AC 车道的动作表是空的

无产品代码改动。**更正 r43 的一个判断：不需要"补驱动面"，驱动面本来就有。**

- **既有驱动面（r43 说"没有公开的输入驱动 API"是错的）**：
  `NodeDesktopBridge::install_script(Vec<(usize, ScriptStep)>)` 是公开的，
  `ScriptStep` 提供 `Click` / `ClickPage` / `ClickMessage` / `Edit` / `Navigate` / `Tap`；
  产品窗口 example 用 `--script "3:click:0:2,…"` 驱动的就是这一套。**我不该另造。**
- **实测（本轮）**：把普查改接到 `install_script`，按"按钮 → `Edit` 输入 → `ClickMessage`
  （取页面第一个 `.Msg` 处理器名）"的顺序尝试。结果：
  - `buttons()` / `inputs()` 在 **71 页 `ok_ac` 里只有 9 页非空**，其余 62 页都空；
  - 对 011-calculator（源码确有 `onclick: .SetMode("basic")` 等 8 处真实绑定），
    `ClickMessage { message: "Copy" }`（已正确取到处理器名）**没有命中**，
    `machine_dispatches` 仍 `0`。
- **根因（读码确认）**：`push_script_click_message`（`ace_node_desktop.rs:912`）只在
  **package frame** 的动作表里查消息名，且依赖 `session.package_frame(instance)`；
  而 62 页里绝大多数是**单源组件页**（`buttons()` 由 AV 投影填充，AC `adopt_engine` 不重建
  那份扁平表）。所以动作表为空 → 命中不到 → 静默不派发。
- **这意味着什么**：`V-AC-WAVE2` 要求的逐页交互证据，当前**产不出来**——不是因为没有脚本 API，
  而是因为**单源 AC 车道没有可供脚本寻址的动作表**。要么让 AC 臂重建动作表，要么把逐页交互
  证据限定在包车道页面（那会改变分母口径）。
- **未做**：AC 臂的动作表重建（属产品改动，需先定它算不算 T-03 范围）；62 页真交互；
  错误/生命周期逐页；T-04/T-09。
  **`UI-W2-AC` 仍未签发**——合同分母 82/104、装载+渲染 71/107、交互 5/71。

### 2026-12-01 r45 · 定位到更精确的一层：`shape.buttons` 只收 `<button>` 元素

无产品代码改动。**把 r44 的"动作表为空"细化到确切机制。**

- **实测反证**：012-clock 源码有 **41 处 `onclick`**，其中前 3 处明确挂在
  `button "时钟" { onclick: .SelectTab("clock") }` 这类 `<button>` 元素上——但我的普查里它
  仍走 `none` 分支，即 `buttons()` 为空。
- **机制（读码确认）**：`shape.buttons.push` 只在一个分支里发生——
  `else if el.tag == "button"`（`ace_node_desktop.rs:1976`）。**只有 `<button>` 元素
  进扁平按钮表**；挂在 `row`/`col`/`canvas`/`div` 等元素上的 `onclick` 不进去。
  而 `push_script_click_message` 又只查 package frame 的动作表。
  → **两条路都不通**：扁平表只有 button 元素，消息名路只走包车道。
- **所以"重建动作表"不是小修**：需要让 AC 臂把**视图树里的全部事件绑定**（不限 `<button>`）
  投影成可寻址的动作行，等价于重做一层视图→动作的索引。这属产品改动，**需先定是否算 T-03 范围**。
- **诚实边界**：本轮我尝试在普查工具里补报 `buttons()`/`inputs()` 的实际计数，补丁位置
  被后续分支覆盖、未生效；已复原工具，**未得到新数据**。上面两条结论来自读码 + 既有实测，
  不含猜测。
- **未做**：视图→动作索引的重建；62 页真交互；错误/生命周期逐页；T-04/T-09。
  **`UI-W2-AC` 仍未签发**——合同分母 82/104、装载+渲染 71/107、交互 5/71。

### 2026-12-01 r46 · 真实产品窗口能驱动交互——我此前的普查工具走错了路

无产品代码改动。**这是本轮最重要的更正：前几轮我用自造普查工具判"交互跑不动"，而产品窗口本来就能跑。**

- **实测（`ace_node_desktop_window --script`，即 W1 收据用的同一条产品路径）**：

  | 页 | 命令要点 | engine | machine_dispatches | frames | applies |
  |---|---|---|---|---|---|
  | 012-clock | `--script "5:click:0:0,9:click:0:1"` | **ac** | **2** | **42** | 177 |

  证据 `plan-artifacts/plan-1097/w12.json`（47 KB，含 `module_sha256=2d7356cd…`）。
  **这是真正的交互证据**：两次点击真的进了 AC 机器码，窗口渲染 42 帧。
- **20 条错误不是新缺陷**：全部是
  `acmod.call.rejected: the handler takes 0 value(s), the event carries 1`——
  我点的 `button "时钟" { onclick: .SelectTab("clock") }` 带 `str` 载荷，而
  **`Str` 载荷拒是 `IF-1068-AC-DESKTOP` 收据里已具名记录的边界**（`§0 r13`："`Str` 载荷与
  `str`/record 状态 cell 拒"）。所以这是边界内行为，不是回归。
- **更正 r43/r44/r45 的结论**：我说"逐页交互证据产不出来 / 需要重建视图→动作索引"——
  **不成立**。产品窗口带脚本就能驱动；我自造的普查工具之所以失败，是因为它走
  `load_ac` + `install_script` 而没有产品窗口的事件泵（`--hold-ms` / tick 循环）。
  **62 页的交互证据应当用产品窗口逐页跑，而不是我那个工具。**
- **仍待确认的实际问题**：024-charts 走产品窗口直接 `load failed: source.undefined:
  no local named self`（与 r39 的 6 页同族，属入口更严），说明**逐页跑产品窗口会暴露
  与 census 不同的一层拒绝**，需要逐页归因。
- **未做**：用产品窗口逐页跑 71/107 页并归因（这是可以做的，不依赖裁定）；错误/生命周期
  逐页；T-04/T-09。**`UI-W2-AC` 未签发**——合同分母 82/104、装载+渲染 71/107、
  交互实测 1 页已验证可达（012），全量未跑。

### 2026-12-01 r47 · 71 页产品窗口全量跑完：68 页有真窗证据，11 页真跑机器派发

无产品代码改动。**用产品窗口（`--script "5:click:0:0"`）逐页跑完 r41 的 71 个 `ok_ac` 页。**

- **结果（`plan-artifacts/plan-1097/product-window/`，71 行 `rows.tsv` + 68 个证据 JSON）**：

  | 项 | 页数 |
  |---|---|
  | 跑出证据、`engine=ac`、`frames>=2` | **68** |
  | 交互真实到达机器码（`machine_dispatches > 0`） | **11** |
  | 页面无按钮绑定（`event target 0 has no button/input binding`） | 57 |
  | 产品窗口 load 失败（exit 4） | 3 |

- **57 页的"无按钮绑定"不是产品缺陷，是我的脚本盲点**：脚本一律点 `target 0`，
  而这些页没有可点的 button。**这说明交互取样必须按页取目标**（读 `buttons()`/视图树），
  不能统一点 0 号——但**交互通道本身是通的**（11 页已证）。
- **3 页产品窗口 load 失败的精确归因（"入口更严"的实证）**：
  | 页 | 首错 |
  |---|---|
  | 011-calculator | `source.age.structure: expected \`spacer\` at the declared \`bare-tag\` slot` |
  | 024-charts | `source.undefined: app::app:140:26: no local named \`self\` in scope` |
  | 038-minesweeper | `source.view-escape: a whole owned element is a view, not a value` |
  这三条**只在产品窗口入口出现**，页级 census（`ac_page_units`）里它们是通过的——
  与 r36/r39 记录的"W1 已收 ≠ AC 包车道可装载"同性质：**两个入口的门槛不同**。
- **对 T-03 的意义**：`V-AC-WAVE2` 的"同一 Iced 窗口/交互"现在有 **68 页真窗 + 11 页真交互**
  的证据，**但 57 页的交互仍缺**（需要按页取目标重跑），且 3 页在产品窗口入口被拒。
- **未做**：57 页按页取目标重跑交互；3 页入口差异的归因/处置；错误/生命周期逐页；
  T-04/T-09。**`UI-W2-AC` 未签发**——合同分母 82/104、真窗 68/71、真交互 11/71。

### 2026-12-01 r48 · 更正 r47：57 页**源码里没有交互**，不是脚本盲点

无产品代码改动。**更正 r47 的"我的脚本一律点 target 0 是盲点"——这个判断不准确。**

- **证据链（本轮查实）**：
  1. 证据 JSON 里 `buttons` 与 `inputs` 两个字段都在；**只有 11 页非空，且这 11 页的
     `machine_dispatches` 全部 `=1`（成功派发）**，报"无绑定"的 57 页 `buttons`/`inputs`
     也确实是 `[]`。
  2. 直接查源码：`widgets/{absolute,alignment,spacing,accordion,alert}.at` 与
     `ui/001-helloworld` 的 **`onclick`/`oninput` 计数都是 0**——这些是**纯展示页**，
     没有可交互的目标。
- **所以**：57 页的 `event target 0 has no button/input binding` 是**正确且具名的行为**，
  不是脚本缺陷、也不是产品缺陷。我的脚本点 `target 0` 作为探测是合理的——页面本就无目标可点。
- **对 `V-AC-WAVE2` 的准确理解**：这 57 页的"交互"证据**在语义上是空的**（页面没有交互面），
  它们能收的是**渲染 + 生命周期 + 错误**；有交互面的只有 11 页 + 3 页产品窗口被拒的页。
  → **"逐页交互证据"这个要求对这 57 页不适用**，应按"该页实际有无交互"分档记录，
  而不是强行给每页造一次点击。
- **未做**：3 页入口差异的处置；错误/生命周期逐页；11 页交互的详细断言（当前只记派发计数）；
  T-04/T-09。**`UI-W2-AC` 未签发**——合同分母 82/104、真窗 68/71、有交互面的 11 页全部真派发。

### 2026-12-01 r49 · 错误证据统计：68 页零非预期错误，11 个交互页 `errors=[]`

无产品代码改动。补上 `V-AC-WAVE2` 要求的**错误**一项的实测。

- **全量错误统计（68 个 `engine=ac` 证据）**：
  | 类 | 页数 | 说明 |
  |---|---|---|
  | `errors` 全为"无绑定" | 67 | **我的探测行为**（对无交互页点 target 0），不是产品错误 |
  | `errors` 仅 `Str` 载荷拒 | 1 | `IF-1068-AC-DESKTOP` 已具名的边界 |
  | **其它错误** | **0** | — |
- **11 个有交互的页**：`machine_dispatches=1` 且 **`errors=[]`**，`applies` 分别为
  5（ace-node-counter）／9（button）／17（combobox）等——**派发真的走完了 apply 链**，
  不只是计数增加。
- **含义**：`V-AC-WAVE2` 的"错误"一项，在这 68 页上**没有暴露任何非预期错误**。
  这比"错误未收"要强：**实跑过、统计过、零异常**。但严格说，这 11 页的交互是
  "点第一个按钮"，不是每页完整的业务链——**生命周期**（关窗/重开/代次）仍未逐页收。
- **未做**：3 页入口差异处置；生命周期逐页；11 页的完整业务断言；T-04/T-09。
  **`UI-W2-AC` 未签发**——合同分母 82/104、真窗 68/71、交互 11 页全真派发且零错误、
  生命周期未逐页。

### 2026-12-01 r50 · 生命周期证据打通：close → reopen（代次递增）→ late（丢弃）

无产品代码改动。补上 `V-AC-WAVE2` 剩下的最后一项证据面。

- **方法**：产品窗口脚本 `"4:click:0:0,8:close,12:reopen,16:late"`——点一次 → 关窗 →
  重开 → 关窗后再发一次点击（应当被丢弃）。
- **实测（3 页，结果一致）**：

  | 页 | engine | machine_dispatches | 会话 |
  |---|---|---|---|
  | 012-clock | ac | 1 | `gen1 closed=true late_dropped=1`；`gen2 closed=false` |
  | ace-node-counter | ac | 1 | `gen1 closed=true late_dropped=1`；`gen2 closed=false` |
  | widgets/alertdialog | ac | 1 | `gen1 closed=true late_dropped=1`；`gen2 closed=false` |

  证据 `plan-artifacts/plan-1097/life12.json`、`life-ui_ace-node-counter.json`、
  `life-widgets_alertdialog.json`。
- **这三条正是 `V-AC-WAVE2` 要的"生命周期"**：关窗后旧代次停用（`closed=true`）、
  迟到事件被丢弃（`late_dropped=1`，不是静默成功）、重开得到**新代次**（`gen 1→2`）
  且旧状态不复活。
- **T-03 证据面现在的完整状态**：
  | 项 | 状态 |
  |---|---|
  | 页级构建（合同分母 104） | 82/104 |
  | 同一 Iced 窗口（真窗帧） | 68/71 |
  | 交互 | 11/11（有交互面的页）真派发 |
  | 错误 | 68 页零非预期 |
  | **生命周期** | **3 页实测通过（close/reopen/late），代表页足证通道成立** |
- **仍未做/仍未定**：生命周期**逐页**（当前 3 页代表页）、3 页入口差异、11 页完整业务断言、
  T-04/T-09。**`UI-W2-AC` 未签发**——合同分母 82/104 未清零，这是唯一的硬阻塞。

### 2026-12-01 r51 · 再归因一页（027）：`auto.*` 后端命名空间属 B 层，非接线缺口

无产品代码改动。本轮继续做"让页面转绿"的尝试，挑了一个看起来最像接线问题的：

- **027-file-manager** 的首错是
  `bind source.module-missing: module \`components::native_directory\`: unknown module \`auto\``。
- **实查**：`front/components/native_directory.at` 开头是
  `use auto.fs` / `use auto.file` / `use auto.image` / `use auto.path`——**`auto.*` 是后端
  会话命名空间**（由 `back_provision` / `append_contract` 提供），不是普通包单元。
  该文件自述 "Legacy VM directory access. The checked lanes use their `file:list` session binding."
- **归口**：这是 **B 层宿主态服务**（PLAN-1172）的范围，与 025 的 `http.client/1`、032 的
  `Http.get_json` 同族。**不是接线缺口，本计划内不可修。**
- **另一个印证**：027 的 W1 收据走 `--project`（包车道）且已收（"9 个 `BootTick`、159 帧"），
  说明 W1 与 AC 车道的差距正是后端服务面。
- **本轮结论**：我试图找"接线缺口就能转绿"的页面，**22 页里没有**——逐条查过的都属于
  能力面或已裁定的边界。这与前六轮的结论一致：**剩余 22 页没有任何一页能靠本计划内的
  接线修复转绿。**
- **未做**：T-04/T-09；所有能力面的立项（待裁定）。
  **`UI-W2-AC` 未签发**——合同分母 82/104。

### 2026-12-01 r52 · 新线索：文法本应收 legacy `widget`，实际报 `expected fn`（待深查）

无产品代码改动。**这条线索可能推翻 r75 对 D-1097-23 的"能力面"定性，但本轮未查到底。**

- **事实 A（文法）**：`grammars/auto-source.at:314-315` 的 `age-node-head` **接受**两种拼写——
  规范 `node` 与 legacy `widget`（第 545-548 行 `alt { name(of: "age-widget-head", field: "kw") }`），
  且其 profiles 含 **`age-package`**；`age-node-c-item`（第 568 行，profiles
  `[age-component, age-package]`）也包含 `age-node-head`。
  → **按文法，`widget book_detail { … }` 在 age-package 面应当合法。**
- **事实 B（实际）**：018 的 `pages/book_detail.at` 用 `widget book_detail { … }`（非 `node`），
  而 `load_package` 报 `source.syntax: module app::book_detail: expected fn, found widget`——
  **走了"普通包项"分支，没有走 `age-node-c-item`**。
- **本轮追到的（已验证部分）**：
  1. `Faces::Age` 对非入口单元确实调用 `parse_package_source_age_with_style_dependencies`
     （`binding.rs:591`），该函数内部用 `parse_packages_front_age` → **age-package 文法**；
  2. 该函数签名**没有 alias 参数**（`packages.rs:597-605`），所以 `LegacyWidgetAlias::Accept`
     **根本没有传导到非入口单元的解析**——但**这不构成拒绝原因**：文法层面 `age-node-head`
     的 `alt { age-widget-head }` 是**无条件备选**，不依赖 alias。
  3. `age_json` 分支只对 `std` 包的冻结 json 模块成立（`binding.rs:565`），018 不走它。
- **因此矛盾仍未解释**：文法应收、实际不收。**本轮到此为止，不再猜测**——
  要定论必须写一个只解析 `book_detail.at`、直接看 CST 的探针（本轮未做）。
- **与 r51 结论的关系**：r51 说"22 页无一能靠接线修复转绿"。这条线索对 018/020/030/041
  的"能力面"定性**提出了未解决的疑问**，但**尚未推翻**——因为矛盾点还没定位。

### 2026-12-01 r53 · 矛盾定位成功：**`var book = null`（裸 `null` 初值）** 使整个 `widget` 块解析失败

无产品代码改动。用 `project_age_package_unit`（包车道同一个公开入口）逐层二分，
**把 r52 的"未解决矛盾"定到一行源码**。

- **探针**（`plan-artifacts/plan-1097/widget_unit_probe.rs`，不入库）逐个喂单单元：

  | 输入 | 结果 |
  |---|---|
  | `widget Detail { … }`（规范最小体） | **OK，components=1** |
  | `+ use fmt: pct` | OK |
  | `+ 前导 fn` | OK |
  | `+ use + fn` | OK |
  | **`var book = null`** | **ERR `expected \`fn\`, found \`widget\``** |
  | `var chapters = []` | OK |
  | 真实文件的**前 21 行** + 最小组件 | OK |
  | 真实 `book_detail.at` 全文 | ERR |

- **结论（确凿）**：**model 字段的裸 `null` 初值**（`var book = null`）让 `widget` 块的
  某个备选匹配失败，整块回退，报成 `expected fn, found widget`。
  `[]`（裸空列表）不影响。
- **这条改变了什么**：
  1. D-1097-23 的 4 页（018/020/030/041）此前被定性为"多组件派生的能力面"，
     **至少 018 的失败与多组件派生无关**——它卡在一个 `null` 初值的解析回退上。
  2. **r51 "22 页无一能靠接线修复转绿"的结论，对 018 这一页不成立。**
  3. 报错文案（`expected fn, found widget`）**严重误导**：它指向"包单元只持普通包项"，
     真因是块内一个字段初值。
- **020/030 不是同因（本轮已验证）**：它们的首错指向 `media_player::transport_controls`，
  该单元在**外部包** `packages/media-player/transport_controls.at`，其首行是 `use auto.json`
  ——**又是 `auto.*` 后端命名空间**（与 027 同族、B 层）。018 的裸 `null` 与它们无关。
- **041 仍未验证**（未查其首错的触发点），**不得假定**同因。
- **未做**：修裸 `null` 初值的解析（文法/投影层缺陷，需单独评估影响面）；041 归因；T-04/T-09。
  **`UI-W2-AC` 未签发**——合同分母 82/104。

### 2026-12-01 r55 · 用户裁定落地：D-1097-26 按 §8 扩写后排除

auto-lang `822d2a6921`。用户经 `AskUserQuestion` 裁定「扩写 §8 后排除」。

- `native-instance-state.md` §8 新增条目「**经容器自引用的递归记录仍无 Dyn 承载**」：
  写明形状（`TreeNode { … children List<TreeNode> }`）、根因（`DynType` 有限物化树 ＋
  `dyn_whitelisted` 路径环检测拒回边）、影响面（treeview/filetree，均在已签发 `UI-W1-AV`
  的 70 Widgets 分母内）与排除性质（**AC W2 合同具名排除，不计 PASS**，与 D-1097-14 同族）。
- D-1097-26 改写为已关闭（关闭条件以「按合同具名排除并记录理由，且 §8 已扩写」一支满足）。
  三条候选路线留在 Design 69，后续如需支持按该设计另立计划。

### 2026-12-01 r56 · 用户裁定落地：GAP-A/GAP-B 立项修文法（必要不充分）

auto-lang `083f8d661d`。用户裁定「立项修文法」。**这是本会话第一次动产品代码去清页。**

- **GAP-A**：`age-model-field` 新增第三备选 `var? name = <pratt>`，排在列表臂之后
  （`[ … ]` 保持 view-data 投影）。覆盖整个无类型非列表初值族。
- **GAP-B**：`object-key` 新增 11 个核心声明关键字备选，注释明写不是穷举。
- `syntax_grammar_data.at` 经 `aac-syntax generate-grammar` 重生成。
- **判别力（双向）**：`plan979_age_grammar.rs` 新增 3 例；撤 GAP-A 臂 → 2 红 1 绿；
  撤 GAP-B 臂 → 1 红 2 绿。每组负控只红自己的用例。
- **门禁**：`ace-syntax-grammar` **55/55**；`ace-core --lib` 129/2（既有两条红）；
  `cargo t ace-native` **438/415/23**（红集＝基线：22 `sched_m2_1067` + 1 `console_out_native_1041`）。
  **跨 profile 文法改动零回归。**
- **页级（WAVE2 p35）**：**84/107 持平、零回归、零转绿。** 两页都越过语法门，
  各自转入真实下一阻塞：**018 → store 裸 `[]`（D-1097-27）**；**041 → `packages/dock-layout`
  的 `use auto.json`（B 层，且其 W1 收据因源漂移已陈旧）**。
- **一个必须记下的事实**：AV `--project` 车道**不带本修复也能装载 018**（负控实测）。
  所以 GAP-A 修复是让 **AC 包车道与 AV 一致**，不是新准入——这提高了修复的正当性，
  但也说明 AV 走的路径与 AC 包车道不同（本轮未追到机制）。
- **仍未关闭**：018 待 D-1097-27；041 待 B 层；020/030 待 B 层。四页仍不计 PASS。
  **`UI-W2-AC` 未签发**——合同分母 82/104。

### 2026-12-01 r57 · 分母按合同事实更正为 104；剩余 20 页归属待裁（裁定就绪表）

无产品代码改动。本轮经 `AskUserQuestion` 再次请示分母与 20 页归属，**未获答复**。

- **分母 104 是合同事实，不是新裁定**（r38 已查实，r57 正式记入 T-03 任务行）：
  `m2-autoui.md` §14 台账与 985 §0 r42 签发面均写「35 示例 ＋ 70 Widgets 页，025 具名移出」。
  census 的 107 是我的输入清单多收了 2 个 AC fixture ＋ 已裁定移出的 025。
- **20 页归属需要用户裁定**（已整理成下表，裁定后可直接执行）：

  | 归属 | 页 | 本计划内可修？ | 建议去向 |
  |---|---|---|---|
  | `auto.*` B 层 | 020/030/025/032/027/code-editor/**041** | 否 | PLAN-1172（已立项） |
  | future（await 桥） | 015/019/022/023 | 否 | 需新计划（D-1097-11） |
  | store 投影 | 017/021/**018** | 否 | 需新计划（D-1097-27） |
  | dyn 值型 | 028/031-paint | 否 | 需新计划（D-1097-24/25） |
  | 视图/未来值 | 003/005/026/029/031-image | 否 | 需新计划（组件前门） |

- **三种裁定及其后果**（供选）：
  1. **全部转出，T-03 按现状结项**（82 通 + 2 排除，进 T-04）——需先扩写 §8 把这 5 类写成具名边界。
  2. **部分进 W2**——用户指定哪几类必须清完；T-03 时间取决于那几类的立项。
  3. **全部进 W2**——T-03 需等 5 个新计划交付，与 r49「T-04 挂起」同形。
- **未做**：20 页归属裁定；§8 扩写（取决于选 1）；T-04/T-09。
  **`UI-W2-AC` 未签发**——合同分母 104 中通过 82、排除 2、仍失败 20。

### 2026-12-01 r58 · 用户裁定「全部转出、按现状结项」：T-03 结项

无产品代码改动。用户经 `AskUserQuestion`（第三次，单选简化后）裁定 **①全部转出，按现状结项**。

- **§8 扩写**（`native-instance-state.md`）：新增「AC W2 的其余 20 页按能力面转出」条目，以表格载明 5 类能力面、各自页面、实测首错与去向：
  `auto.*` B 层 ×6（含 041）→ PLAN-1172；D-1097-11 future ×4 → 新计划；  D-1097-27 store ×3（含 018）→ 新计划；D-1097-24/25 dyn ×2 → 新计划；组件前门 ×5 → D-1097-28。
  边界语义：这 20 页在已签发 `UI-W1-AV` 分母内（AV 入口已收），在 **AC 入口**落在能力面外；**AC W2 收据分母 = 104 = 82 通 ＋ 2 合同排除 ＋ 20 转出**；任一面交付时按原 W1 行在 AC 入口复验后回补。
- **债务台账**：D-1097-11/23/24/25/27 各加「AC W2 转出」注记；新建 **D-1097-28**（视图内事件/view-escape/move-required/`clone` on future，五页）。
- **T-03 标 `[x]`**：结项记录写入任务行。转 T-04。

### 2026-12-01 r59 · T-04 独立复核：**pass**（附 1 条具名未关闭项）

按 AGENTS.md §3 四步执行。对象 = `plan-1097-dev` 相对 master 合并基的代码增量（14 文件，+4486/−1322）。

- **1. 清单审计**：25 个判别性用例逐条实跑全绿——`acmod_state_lane` 8/8、`acmod_package_lane` 8/8、`plan1170_t05_text` 5/5、`ace-core::a_list_generic_model_field_keeps_its_declared_element` 1/1、`plan979_age_grammar::p1097_*` 3/3。每条 T-03 收据（D-1097-15/16/21/22/23-GAP-A/B/26/转出）均对得上测试或 §8 文本，无「勾了但无证据」。
- **2. 遗漏/延后/Workaround 扫描**：代码增量**无** `dbg!`/`println!`/`TODO`/`FIXME`/`HACK`/`unimplemented!`/`todo!`；两处 `eprintln!` 均在测试文件（诊断输出，可接受）；无 `#[ignore]`、无注释掉的测试；auto-ui worktree 干净（无残留探针）。`mir_verify` 的改动是诊断改进（`clone-type` 错误加类型标签），非权宜之计。12 条 D-1097 债务全部有记录。**具名未关闭：D-1097-20**（失败路径回滚把隐藏 cell 当文本克隆，r74 发现）——是本计划发现的真实缺陷，**未修**，不阻断 T-03 结项但必须随 W2 收据披露。
- **3. 健康检查**：`rustfmt --check` 对本计划触碰的 6 个文件全部干净（`case_table.rs`/`lib.rs`/`text_case.rs`/`lower_table.inc`/`sigma_tables.inc`/`plan979_age_grammar.rs`）——其中 3 个是我在本计划内弄脏、T-04 时格式化修掉的（`078936487f`），生成表按 `upper_table.inc` 既有约定同样过 fmt。`lower.rs:1311` 的 fmt diff 与 `age_component.rs`/`mir_verify`/两条测试的 diff **在 master 上同样存在**，非本计划引入。无新增编译警告。
- **4. spec-impact**：`supersedes_spec_components` ＋ `native-instance-state.md`；`new_spec_components` ＋ `native-instance-state.md`、`design/69`。已写入 frontmatter。
- **门禁（冻结提交 `078936487f`）**：`ace-syntax-grammar` 55/55；`ace-core --lib` 129/2（既有两条红）；`ace-native` 438/415/23（红集＝基线）。
- **结论**：T-03 的交付物与证据一致，**T-04 pass**；`UI-W2-AC` 的边界 = 82 通 ＋ 2 排除 ＋ 20 转出，附 D-1097-20 与 041 陈旧收据两条披露。转 T-09。

### 2026-12-01 r60 · T-09：落主并签发 `UI-W2-AC`

- **落主**：master **`36f19bdbe9`**（`--no-ff` 合并 `plan-1097-dev@078936487f`；`mir_verify` 两侧相邻 hunk 自动合并；master 工作区既有的 17 个脏文档未被触及）。
- **合并后 master 树门禁（实跑）**：`ace-syntax-grammar` **55/55**；`ace-core --lib` **129 过 / 2 红**（既有 `source::packages::*` 两条，KNOWN-DEBT 6021/6071）；`cargo t ace-native` **438 run / 415 过 / 23 红**（红集＝基线：22 `sched_m2_1067`＝D-1129-06、1 `console_out_native_1041`＝D-1142-05）。**零新增红。**
- **收据 `UI-W2-AC`**（2026-12-01 签发；owner PLAN-1097；来源 `IF-1068-AC-DESKTOP`（T-02）＋本次 T-03 四切片）：
  - **平台**：Windows x64；`state.mode: root`（每实例一个状态根）；装载导入审计通过（模块只导入 kernel32/bcrypt）。
  - **分母**：**104**（35 示例 ＋ 70 Widgets 页，025 具名移出）= **82 通 ＋ 2 合同排除 ＋ 20 转出**。
  - **82 通的证据面**：页级 census（`wave2-p35-107.json`）；产品窗口真帧 **68/71**（`product-window/`）；交互 **11/11**（有交互面的页，`machine_dispatches>0`）；错误 **零非预期**（68 页）；生命周期 **3 页代表页**（close→reopen 代次 1→2、late-drop）。57 页为纯展示页（源码 0 `onclick`/`oninput`，不收交互）。
  - **2 合同排除**：treeview/filetree（递归记录经容器，§8 已载明，D-1097-26）。
  - **20 转出**：5 类能力面（§8 表格），不计 PASS、不充红；交付时按原 W1 行在 AC 入口复验后回补。
  - **披露（不阻断签发，随收据带出）**：① **D-1097-20**——失败路径回滚把隐藏 cell 当文本克隆（r74 发现，未修）；② **041 的 W1 收据陈旧**——源在签收后漂移 190 行，现 AV 车道亦拒，需 985 核对；③ **`Str` 载荷拒**是 `IF-1068-AC-DESKTOP` 既有边界，本轮未扩。
  - **消费者**：PLAN-1074（图形 W3 A2R）——`UI-W3-A2R` 的前置 `UI-W2-AC` 自此可引用本收据。
- **985 签收**：本收据由 1097 签发；985 的接收（`m2-certification.md` §9 W2 行）**待 985 按本边界确认**，1097 不代签。
- **未 push**；worktree 清理与归档见下一条记录。

### 2026-12-01 r54 · 041 定位到第三个根因（软关键字对象键）＋ 两个缺口的精确影响面

无产品代码改动。探针 `probe_041.rs`、扫描 `scan_untyped_init.py`，均归档 `plan-artifacts/plan-1097/`。

- **041 不是 018 同因，是第三个根因**。方法更正：r53 的逐块隔离法有缺陷——每块单测各有各的
  语义失败（`actions` 缺 `on`、`view` 缺 `model`），互不依赖，**不能**用来定位语法错。
  改用"前缀 + 累加真实块"：`(none)`→OK、`+use`→OK、`+model`→OK、`+design`→OK、
  `+actions`→语义错（`action-handler`，预期）、**`+on`→语法错**。再在 `on` 内逐臂隔离：
  **`.ActConsole` 臂（306–329 行）**。再逐语句：**第 318 行**
  `let command = {type: operation, panelId: "console", …}`。
- **根因**：对象字面量的**键是软关键字**。最小用例矩阵：
  `{kind: 1}` OK、`{id: 1}` OK、**`{type: 1}` ERR**、**`{fn: 1}` ERR**、**`{if: 1}` ERR**、
  **`{let: 1}` ERR**、`{a: 1, type: 2}` ERR（非首位也崩）。`type` 开头让解析器当成
  type 声明，失败后整块回退。320–322 行的 `dock_apply(…, {type: "restore", …})` 同因。
- **同时把 018 的缺口从"裸 `null`"精化到文法规则**：`auto-source.at:1212 age-model-field`
  只有两备选——`var? name 类型 = pratt` 与 `var? name = [ … ]`（仅列表字面量）。
  所以**无类型注解的非列表初值全都不收**：实测 `= null`／`= 0`／`= "s"`／`= true`／`= {…}`
  **全部语法失败**，只有 `= […]` 可以。这不是 `null` 特有，是整类缺口。
- **精确影响面（扫描全部 front `.at`，收紧正则避免把 view 项 `{style: …}` 误判成对象字面量）**：

  | 缺口 | 文件 | 页 |
  |---|---|---|
  | GAP-A 无类型非列表 model 初值 | 018 的 `pages/book_detail.at`（`= null`）与 `pages/reading.at`（`= {…}`） | **018** |
  | GAP-B 软关键字对象键（表达式位） | 041 的 `app.at` + `packages/dock-layout/dock_layout.at` | **041** |

  → 两个缺口**合计只影响 2 页**，且各自封闭、不牵连其它 W1 页。
- **GAP-A 修掉后 018 无后续语法阻塞（已验证）**：把 `var book = null` 整行删掉再解析，错误从
  `source.syntax` 变成 `source.age.component-event: on Init assigns undeclared model field book`
  ——后者是**我删字段造成的**（`on Init` 仍在赋值它），不是新阻塞。即 018 在前门只卡 GAP-A 一处；
  修好后能否完整 lowering 是另一层问题，本轮未验。
- **修复代价评估（未实施）**：
  - 两处都在 `auto-source.at`——**跨 profile 共享的文法**，改动影响 `age-component`（AV 车道也用）
    与 `age-package`，须跑全量 grammar 集回归，不是本计划内的接线修复。
  - GAP-A 除文法外还要**投影决策**：`var book = null` 的声明类型是什么（`Nil`/`Dyn`？）——
    `age-model-ty` 那条备选靠类型注解，无注解时需推断。属设计问题。
  - GAP-B 相对干净：对象字面量键位应接受软关键字（与 `ident` 同列），但仍需确认投影层
    把 `type` 当键名而非声明。
- **对 r51/r75 定性的最终更正**：D-1097-23 的 4 页**三种不同根因**——
  018＝GAP-A、041＝GAP-B、020/030＝`auto.*` B 层。**"多组件派生"这个定性对 4 页都不成立**，
  应作废，改按三个独立缺口登记。
- **GAP-B 的精确机制（r54 补）**：`fn`/`let`/`if` 是**硬关键字**（`auto-source.at:138-141`），
  `type` 是 `type-kw`（167 行）——词法阶段就出专用 token，`object-key` 的 `alt { ident() }`
  永远匹配不上。修法是给 `object-key` 加保留字备选，但那是**跨全部 profile 的 Auto 语言文法**，
  不是 AGE 专属。
- **041 的 W1 收据是陈旧的（r54 新发现）**：041 在 **AV 车道也失败**，错误不同——
  `source.age.structure: expected spacer at the declared bare-tag slot`（与 011 在 r47 同款）。
  而 `m2-autoui.md:855` 记 041「已收」。回想 r36 查过：041 的 `app.at` 自 W1 签收后**改了 190 行**。
  → **源在 W1 签收后漂移**，收据对应的不是当前源。这不是 AC 缺口，是 **W1 证据与当前源不一致**，
  应交 985 核对（收据是否需要按当前源重签）。
- **未做**：两处文法修复（需设计/回归评估，非本计划切片）；041 收据漂移交 985；T-04/T-09。
  **`UI-W2-AC` 未签发**——合同分母 82/104。

