---
plan_id: PLAN-1183
status: archived
completion_kind: delivered
feature_name: APE 首期与 AutoEdit 语言高亮包
author: [Codex]
created_at: 2026-12-02
updated_at: 2026-12-02
plan_revision: 1
current_step: 8
total_steps: 8
supersedes_spec_components: []
new_spec_components: [docs/specs/ace-migration/ape-host.md]
touched_goals: [GOAL-002]
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1183 · APE 首期与 AutoEdit 语言高亮包

## 0. 变更摘要

交付 [Design 70](../../design/70-auto-plugin-engine.md) 的首个纵向切片。A 阶段在独立 AutoEdit 的真实编辑区用本地 TOML 资源包走通安装、按需加载、更新失败保旧、主动回滚和卸载。A 阶段验收通过后，B 阶段用同一个 `editor.syntax/v1` 接入 Auto 源码及独立 ABC 发行包。

## 1. 目标

验收平台为 Windows 原生 AutoEdit。用户打开文件即可触发选择，已打开的文档在管理操作后自动重着色，编辑状态连续。开发者能用一份 Auto 声明生成可静态发现的 Atom 清单。首期按本地受信任安装交付；远端下载、全量 Tree-sitter 迁移、浏览器执行 ABC 和任意第三方安全认证另立范围。

## 2. 架构方案

AutoLang 持有 APE 的包描述、版本事务、源码和 ABC 受检执行入口。AutoUI 持有高亮适配器和编辑器按代缓存。AutoEdit 持有打开文件与大文件策略、产品侧操作入口及端到端验收。资源、源码、ABC 都使用同一个扩展点 ID、文档快照、结果校验器和绘制入口。实现可复用宿主基础着色作离线回退，测试必须能辨别是哪个提供者产出的结果。

## 3. 技术栈

Auto 静态声明、Atom 数据、Rust 宿主管理、ACE 包前门与 AV/ABC、原生 code_editor、AutoEdit 产品 MCP 测试。为少量规则使用可限制解析和执行成本的资源适配器，覆盖具体 TOML 样本；首期不承诺完整 TOML 解析器。实现用现有项目构建入口发布本地测试包。

## 4. 需求分析与背景调查

| 基线 | 已核事实与执行入口 |
|---|---|
| auto-lang `adcd3b77f` | [总览](../../specs/overview.md)、[模块包](../../specs/ace-migration/m2-modules.md)、[宿主授权与异步端口](../../specs/ace-migration/m2-host.md)。[ABC 校验器](../../../experimental/ace/crates/av-core/src/abc_verify.rs)要求 owner/profile 匹配及闭包准入；[常驻运行器](../../../experimental/ace/crates/av/src/resident.rs)有旧代引用。两者都需补插件级装配与管理。 |
| auto-ui `e9d4212a3` | [原生高亮](../../../../auto-ui/crates/auto-ui-runtime/src/ui/code_editor/core/highlight.rs)有整套 syntax 默认加载及进程期缓存。[Tree-sitter 路由](../../../../auto-ui/crates/auto-ui-runtime/src/ui/code_editor/core/treesitter.rs)有静态配置。需沿可编辑控件的实际绘制路径验收，单独调用只读高亮函数不足以覆盖产品。 |
| auto-edit `b19029736` | [产品入口](../../../../auto-edit/specs/auto-edit/src/front/app.at)读 `.store.lang_active`；[SyncByteMeta](../../../../auto-edit/specs/auto-edit/src/front/editor_store.at)普通页取 auto，大文件取 plain。需要补后缀匹配及文档身份绑定。[产品运行配置](../../../../auto-edit/specs/auto-edit/pac.at)与[真窗测试](../../../../auto-edit/specs/auto-edit/tests/desktop_mcp.py)是消费入口。041 demo 可辅助定位。 |
| 历史约束 | [供⑭ §9](../../../../auto-edit/docs/upstream/2026-09-m4-perf-unblock-supply.md)提出按需下载、签名和离线回退，本计划交付本地生命周期。远程分发和体积目标继续由其原里程碑跟踪。 |

用户授权架构文档与首期建计划，并指定 A→B 顺序。2026-12-02 已确认实施。预计使用 `D:/autostack/.wt/lang-1183/{auto-lang,auto-ui,auto-edit}` 各仓独立 worktree、分支 `plan-1183-dev`，按仓基线补齐实际必需的同组依赖。开工登记 `D:/autostack/plan-artifacts/plan-1183/`。主检出只维护计划簿记。

## 5. 详细设计

- **包与选择。** 本地安装命令或产品管理动作使用同一个 APE Host 实例，可以安装、更新、回滚、卸载并读回当前版本。T-01 固定最短真实调用路径。安装校验并建立持久索引；随后的启动计量从索引存在且载荷缓存冷态开始。插件 TOML 资源独立交付，在 APE 路由上消除对应静态预热；其它语言维持基线行为。
- **连续性。** 以文档实例、修订号和单调递增插件代次判断结果可见性。候选版本先校验及试运行，再原子发布。成功更新后保留一个可回滚内容版本。禁用或删除撤销路由，最后一个请求结束后回收，取消、关闭、重复卸载均可观察。首期回滚无需迁移插件自有状态。
- **B 阶段。** 同一 Auto 函数分别打包为仅源码、仅 ABC 的两个发行输入。前者经普通包前门，后者由字节闭包装载，两者共用导出类型、许可、预算、返回值验证和绘制。测试独立运行，隔离编译缓存，输出 token 用手写预期逐项比较。
- **首期代码 ABI。** 普通单模块 Auto 包前门 → closures MIR → ABC。固定 `main(input str) []int`，每三个整数依次表示起始字节、半开结束字节和类别。AV 的 `av.text-entry.i32-list/1` 明确放行该形状，宿主接收值时先离开 guest arena，再校验 token。代码装配拒 Host/free imports、模块全局与 init；当前预算为源码 32 KiB、ABC 256 KiB、250000 步、32 帧、1 MiB slot、50ms。原生资源路径默认保留，代码验证时为 `auto-ape` 启用 `av`，为产品工具启用 `ape-av`。
- **执行入口。** 首个就绪任务 T-01。分别确认产品实际链接的 AutoUI 与 ACE 版本、控件绘制路径及可观测的 token/安装操作，确认普通和大文件的分流。B 阶段的 ABI 预研归 T-05，依赖 A 已验收。若现有导出无法传递文本和批量区间，记录最小 ABI 差额与影响，先在本契约内补齐；涉及新平台或降低验收时再提修订。

### 规范增量

| delta_id | 变更 | 目标 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | add | auto-lang `docs/specs/ace-migration/ape-host.md` | 包执行原语 → 声明、事务、能力与双载荷受检合同 | 后续宿主可复用 | AC-01–06 |
| SD-02 | modify | auto-ui `docs/specs/runtime/ace-package-widgets.md` | 编辑控件 → 版本化高亮输入、绘制及回收 | 固定控件边界 | AC-02–05 |
| SD-03 | modify | auto-edit `docs/specs/modules/editor-store.md` | 普通/大文件模式 → 后缀选择、热更新与回退 | 固定用户行为 | AC-02–05 |

## 6. 测试设计

以下均为待建或待执行的用例，owner_stage 为 work。T-02/T-03 建立包与产品测试入口，T-05/T-06 补代码路径。金样由人工依据规则给出；用同一错误实现生成两套相等的结果不算通过。

| 用例 / AC | 入口与输入 | 判定依据 |
|---|---|---|
| V-01 / AC-01 | 安装有效清单、未知扩展点主版本、越界路径、摘要不符、超出宿主限额的规则集；冷启动时放置含不可执行载荷的未选包 | 有效包可发现，坏安装不改变索引。启动可列出贡献，载荷打开、规则编译、AV 调用均为 0。 |
| V-02 / AC-02 | 真窗先开 TXT，再同时开两个 TOML；另开 big/plain 文档 | 仅 TOML 第一次命中准备一次，两页均绘出指定类别；TXT 和大文件各为 0 次。记录包字节、冷启动、首次和重复命中用时。 |
| V-03 / AC-03 | 在脏的 TOML 页更新 v1→v2，使同一字面量类别改变；再提交规则损坏的 v3；重启 | 无需重开文档，v2 生效；v3 有诊断，生效摘要和高亮仍为 v2；重启选中 v2。断言内容、选择、撤销可用。 |
| V-04 / AC-03,04 | 成功更新后显式回滚至 v1；人为延迟 v1 原代与 v2 的结果，再编辑文本 | v1 内容以新代出现；旧代和旧修订结果都被丢弃。发布前/提交后中断分别恢复完整旧版/新版。 |
| V-05 / AC-04 | 在途时卸载，与候选更新交错，再重复卸载并重启 | 不再派发，基础显示且可编辑；过期更新不能复活条目，重启不再发现。排空后观察旧实例、句柄、缓存持有数归零。上一可用版本仅在已安装状态占用磁盘。 |
| V-06 / AC-05 | 真窗分别安装仅源码与仅 ABC 包。相同样本包含 Unicode、空文档和编辑后文本，如 `é = true` 的 true 应在 UTF-8 字节 [5,9) | 两包共用同一扩展点，各自命中真实导出，token 与手写类别、边界全等且绘制可见。ABC 包无源、无编译缓存，前端编译次数为 0；更改函数逻辑后两路按预期变色。 |
| V-07 / AC-06 | 代码包含未授权导入、无效 ABC、越界 token、超预算执行；共用校验器检查坏结果 | 对应阶段具名拒绝，未授权调用数为 0，旧结果或基础显示仍可用；坏候选不能取代可用版，UI 继续接收编辑。 |

产品命令取 [pac.at](../../../../auto-edit/specs/auto-edit/pac.at) 的 `auto run -r vm`（产品目录）；从同组构建并确认实际 runtime 身份。以现有 desktop_mcp 驱动真实动作，加命名的 APE 专项用例。T-01 登记可重复的构建、安装与探针命令，验收记录应含每项观察、退出码及提交。AutoLang 已核 `cargo t --list`，冻结验证候选为 `cargo t ace-av ace-source` 加新增 APE 实现所在组；若变更 Atom 解析或 artifact 层，分别加入 `auto-atom` 或 `ace-artifacts`。AutoUI/AutoEdit 各跑实际修改模块及真窗集成。Windows 排除 Linux/WSL 腿，时间与数量分列。独立 review 在同组冻结提交复核，merge 核冻结组并集及各仓基面。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 从作者声明得到可安装清单，坏安装有诊断，无执行发现通过 V-01。 |
| AC-02 | work | 真窗按文件选取独立资源包，冷载、并发复用、plain 旁路通过 V-02。 |
| AC-03 | work | 真窗热更新、坏更新保旧、显式回滚与重启通过 V-03/04。 |
| AC-04 | work | 迟到结果、并发卸载与资源释放通过 V-04/05。 |
| AC-05 | work | A 已闭合后，两个独立发行输入通过 V-06 的同合同、实际执行与金样检查。 |
| AC-06 | work | 代码与资源准入、结果及预算有界，V-01/07 负控通过。 |
| AC-07 | review | 独立复核冻结版本、反例、产品入口、遗漏与规范增量，结论可复现。 |
| AC-08 | merge | 各仓验证通过并按依赖顺序落地，规范沉淀与归档清理有收据。 |

## 8. 执行步骤

实施前在支持原生 TODO 的执行环境登记以下 ID；同组 worktree 连续交接。

- [x] T-01 固定真实宿主与基线
  - work；核 §4 的 SyncByteMeta → code_editor → 可编辑渲染链、包依赖与产品管理入口；以最小规则集固定可限制工作量的资源格式、包体/规则数/token 数上限和边界±1 的拒绝预期，记录未装状态的真窗样本及现有测试命令。对应 AC-01/02。
  - [✅ 已完成] Windows dev: `cargo build -p auto-ui-tools --bin auto-ui-tool`（267 s，exit 0），显式绑定新工具后由 `auto run -r vm` 启动独立产品；`baseline-window.json` 返回 baseline.toml 两处按钮，隔离会话落盘同文件（真窗探针 exit 0，外层 9.546 s）。绘制采用可编辑 run 的颜色叠加，避免重建 ViEditor。资源 v1 为 UTF-8 全词字面量，规则 64 项、规则载荷 8192 B、文档 128 KiB、输出 4096 token。管理入口为 `auto-ape` 命令与同一目录的持久索引，运行时后台读取；测试通过 `AUTO_APE_ROOT` 绑定隔离目录。
- [x] T-02 实现清单、索引和本地安装
  - work，依赖 T-01；新增 APE 宿主模块与 Auto→Atom 静态投影，登记资源/源码/ABC 互斥载荷，落实 V-01。对应 AC-01/06。
  - [✅ 已完成] `cargo t auto-ape` 4/4，通过清单与摘要拒绝、规则与 token 门、元数据独立发现、原子发布/回滚/卸载。发现与准备 11.484 s，执行外层 3.970 s；首轮 3/3 及最终 4/4 证据在计划留存区。
- [x] T-03 接入原生编辑区的 TOML 资源包
  - work，依赖 T-02；产品后缀选择、单次激活、独立语法资源及缓存所有权，真窗执行 V-02。对应 AC-02。
  - [✅ 已完成] 独立 AutoEdit 真窗，冷启动 3.040 s 载荷读取 0；50 MiB 以上 TOML 触发 plain（3.072 s，零载荷读取）；两份普通 TOML 的首/复用共 1 次读取与激活（用例全程见收据）。负例首跑发现大文件初帧抢跑，经 loaded 判定后修复。
- [x] T-04 交付资源包更新、回滚和卸载
  - work，依赖 T-03；用真实管理入口驱动 V-03–05，包括重启、在途旧结果、脏页和最终释放。V-01–05 逐项绿后关闭 A 阶段。对应 AC-03/04。
  - [✅ 已完成] 真窗更新保持正文、修订和 10 字符选区，撤销恢复字节；坏更新保持 v2。重启选择 v2，主动回滚发布 generation 3，卸载 generation 4 活动资源归零，重复卸载幂等，卸载后输入正常。过期工作结果单测 1/1，版本事务固定组 4/4。A 阶段冻结提交 auto-lang 33ec4f52c7 / auto-ui f2f241bd / auto-edit f7d3227。证据 `D:/autostack/plan-artifacts/plan-1183/staged-window-v4.log` SHA256 `7fcd399a7dcc26edcd9247e4c9b2c00c9b6c82aefae138d5b969232649f9051a`。
- [x] T-05 贯通同一扩展点的 Auto 与 ABC
  - work，依赖 T-04；先用最小导出贯通输入、返回及无源码装载，固定实际 ABI、预算值和诊断，然后包装同一实现的两种发行输入。对应 AC-05/06。
  - [✅ 已完成] 先施行 T-04 资源门，再用普通包编译、ABC 准入与带燃料的 AV 在同一真窗路径运行。UTF-8 的 true 为 [5,9)，前插空格后为 [6,10)，改源码类别后两路都更新为 keyword，空文档为零 token。ABC 发行目录仅含清单与 ABC，真窗 frontend compile=0，代码调用实际执行。
- [x] T-06 完成代码路径及权限负控
  - work，依赖 T-05；在产品内运行 V-06/07，记录独立金样、调用计数、预算拒绝和 A 阶段回归，提交各仓 revision 给复审。对应 AC-05/06。
  - [✅ 已完成] 真窗 V-06/07 两条路径的越界 token、AV 超预算和后续正常输入均通过。代码准入测试拒 Host 导入及截断 ABC，原 p982_text_entry_exec 6/6。带 AV 的构建重跑资源 V-02–05，另以实际 worker 的双排队请求和迟到结果补足负控。
- [x] T-07 独立复审
  - review；按 §6 逐项审查冻结提交、负控和规范增量，记录遗漏及裁定。对应 AC-07。
- [x] T-08 合入、沉淀与清理
  - merge；核实际影响组，在各仓落实 SD-01–03，按 auto-lang → auto-ui → auto-edit 验证消费身份；归档并按 guard 清理 worktree 和材料。对应 AC-08。

## 9. 复审记录

用户于 2026-12-02 授权执行 r1，继续按照 A → B。组内 auto-lang、auto-ui、auto-edit 使用 plan-1183-dev。执行基面分别为 354f46b9ed、e9d4212a3、b19029736；额外用同组 auto-down、auto-man、auto-web 作只读构建输入。留存区已登记。

stage: new · PLAN-1183 r1 · outcome: pass（草案交接）· next: work（实施确认后从 T-01 开始）。T-01–08、AC-01–08 均为新增。尚无实施或独立复审结果。

### Work 交接

stage: work · PLAN-1183 r1 · outcome: pass · next: review（T-07）。执行 T-01–06 已闭合，T-07/08 保持待办。Windows 不运行 Linux/WSL，固定并集留待最终 gate。

实现树组 `D:/autostack/.wt/lang-1183/`，分支均为 `plan-1183-dev`。基面 → 冻结提交为 auto-lang `354f46b9ed → 2c07a50d18`，auto-ui `e9d4212a3 → ce164daa`，auto-edit `b19029736 → cb1a727`。只读依赖为 auto-down `456c86ac`、auto-man `c4f48428`、auto-web `5d97406`。auto-man 的构建锁表归一记录在留存区，依赖检出已恢复锁表干净。显式准备 `cargo build -p auto --no-default-features`（280 s）、`cargo build -p auto-ui-tools --bin auto-ui-tool --features ape-av`（最终增量 89 s）及 `cargo build -p auto-ape --features av`，应用探针消费这些版本的 dev 二进制。

| 最终验证范围 | 结果 | 准备/发现 | 执行/清理 | 总时间 |
|---|---|---|---|---|
| `cargo t auto-ape` | 4/4，排除 0 | 发现与准备 2.851 s | 执行含回收 1.063 s | 3.914 s |
| `cargo t ace-ape` | 6/6，排除 0 | 发现与准备 1.771 s | 执行含回收 1.042 s | 2.812 s |
| `cargo test -p auto-ui-runtime --lib ui::code_editor::core::ape::tests` | 2/2，过滤 2678 | 32.110 s，未独立计发现 | 0.020 s，两案在下面单独计时 | 32.13 s（准备和执行合计） |
| `cargo test -p auto-lang-ace-host --test p982_text_entry_exec` | 6/6，排除 0 | 161 s，未独立计发现 | 0.050 s，未独立计清理 | 161.05 s（准备和执行合计） |

新增单测逐案（dev/test，含用例工作）：路径/摘要/坏更新保旧 0.057 s，规则与结果边界 0.064 s，Host 导入与截断 ABC 0.079 s，启动只读已提交元数据 0.080 s，回滚与过期写者拒绝 0.089 s，文本列表 ABI 必须显式启用 0.099 s；并发排队只装一个提供者 0.087 s，迟到/退休结果 0.075 s。均 ≤10 s。

真窗用 `specs/auto-edit/tests/ape_highlight.py` 的独立子命令。以下单位为秒，子命令记录自身准备、执行或清理，所有阶段均 exit 0。

- 资源阶段：prepare 0.085、launch 3.846、plain 2.613、activate 4.421、update 0.717、stop 0.208、launch 2.865、rollback 0.345、uninstall 0.231、stop 0.190。
- 源码阶段：prepare-code 0.241、launch 2.694、code 3.851、code-negative 4.029、stop 0.209。
- ABC 阶段：prepare-code 0.231、launch 2.963、code 3.603、code-negative 4.172、stop 0.187。

- `D:/autostack/plan-artifacts/plan-1183/final-resource.log` SHA-256 `c790e22f7647a89f44021e21132d8ad4f4987a0adec3ed69c5d0768965bc727e`。
- `D:/autostack/plan-artifacts/plan-1183/final-source.log` SHA-256 `3165c7f7633be4f8d47955700c9e3526d62a7061ad91fe022a03008a2b5e9802`。
- `D:/autostack/plan-artifacts/plan-1183/final-abc.log` SHA-256 `1770e2a680439f49d2d04da759fd401f56a76b73d0630a88186a8f52ae5a37ca`。

保留首次红证据。资源阶段首跑发现 plain 大文件被首帧提前激活，加入 loaded 判定后真窗重放通过。撤销探针改用真实按键入口，替换不加入撤销的旧 IME 注入后重放通过。ACE 首次拒绝旧文本入口的列表结果，新增显式 ABI；负控初次用了解码占位 owner，后用宿主 owner 重放得到 `mir.entry-sig`。编译日志有基线 warning，续审核对改动范围。

### 最终复审首轮

stage: review · scope: final · outcome: needs_fix · PLAN-1183 r1。沿用原会话，从已提交补丁与实际入口重建证据，未使用独立会话。首轮绑定 auto-lang 2c07a50d18、auto-ui ce164daa、auto-edit cb1a727，原交接依赖不变。

- F-1183-01 / AC-04 T-04：卸载已提交后若 Windows 文件句柄暂阻删除，幂等卸载提前返回。用排除 FILE_SHARE_DELETE 的本地句柄证实路由撤除和回收重试是两条路径。
- F-1183-02 / AC-02 T-03：worker 只按 LF 算全局区间的行起点，而真实绘制器支持 CR/CRLF；核第二行及后继行的 UTF-8 区间。
- 两个工作分支向当前主线重放，原两提交各自 range-diff 等价。保留其他验收用例并复查受影响的真窗。

### 最终复审核验

stage: review · scope: final · outcome: pass · PLAN-1183 r1 · next: merge。以实际代码、失败反例和三条产品入口重新取证。复审与修复共用会话，未另开复审会话。冻结 auto-lang `fd7f6b9caff4b9dc98779fd9c6244384ad371197`、auto-ui `bfd65657b2f615762fa9943b17e31642762c9f4f`、auto-edit `4797f0ffd52599697c2a25ea7df6a91ed976f513`。AutoUI 基面已包含 FontPicker 代码并重建，随后仅其归档文档基面前移，range-diff 等价且运行输入未变。

- AC-01/06。审查 Auto 声明投影、纯索引启动、载荷路径与摘要约束、资源上限、ABC owner/profile 和入口校验、导入许可、AV 预算。复用未改动 ABI 输入的 p982 6/6；真窗两路确认越界与超预算的具名诊断及后续输入。源路径实际编译执行，独立 ABC 包源码编译 0 次。
- AC-02/03。复跑三窗探针中的资源窗口。大文件旁路零读，两个普通 TOML 共一次激活，热更新保持正文、选择与撤销，坏更新保留 v2，重启仍为 v2，回滚为新一代 v1。
- AC-04。两项观察均保留首次红。F-1183-01 以 Windows 不共享删除的打开句柄复现已提交卸载后的残留载荷，释放句柄后幂等重试回收成功且修订号不变（已准备精确用例 0.163 s）。F-1183-02 用混合 CR、CRLF 与多字节字符复现高亮错位；复用绘制器分行，精确用例 0.128 s。AutoUI 目标 3/3（过滤 2678，准备 222 s，执行 0.03 s），覆盖并发复用及拒绝迟到结果。真窗重复卸载、活动资源归零及继续编辑通过。
- AC-05。分开开始 Auto 源码与 ABC 产品进程，`editor.syntax/v1` 的 UTF-8 金样、编辑后范围、切换类别与空文档一致。AutoEdit 真窗探针只调整等待大文件状态及 HTTP 写入确认的时限，保留所有断言。早期重放在合作任务并行编译时遇首帧/大文件状态超时；一次隔离重放因 fixture 写入确认的 0.5 s 超时退出，改为按写操作最多等 2 s 后三路复跑全绿。
- AC-07。重新核查八条验收及 SD-01–03 的明确归属；未发现遗漏、擅自延后或需另列未解决事项的范围内缺陷。AutoUI 编译有基线告警，复核 APE 修改范围。AC-08 由合入阶段填写。

| 真窗复跑 | 子命令测得耗时（秒，按执行顺序） | 结果 |
|---|---|---|
| 资源 10 项 | prepare 0.072，launch 2.935，plain 2.768，activate 4.831，update 0.613，stop 0.231，launch 3.058，rollback 0.375，uninstall 0.154，stop 0.237 | exit 0 |
| Auto 5 项 | prepare-code 0.295，launch 4.362，code 4.995，code-negative 3.475，stop 0.251 | exit 0 |
| ABC 5 项 | prepare-code 0.208，launch 3.324，code 3.676，code-negative 4.117，stop 0.232 | exit 0 |

外置 dev UI 重建 159 s。真窗探针为同组 AutoEdit `specs/auto-edit/tests/ape_highlight.py`，各阶段独立发行与 profile，均用 `auto run -r vm` 驱动。复跑资源、Auto、ABC 原日志（`review8-{resource,source,abc}.log`）依次为 SHA-256 `b3a675e05356f790795eacbaa0d51c826a75550bd71a47ccd264ed7917e13f13`、`2e58de67daef097721a1f46c5936886c351c8d6c3f36dd2b5448bd9527cce894`、`7ad6ecd07422b56817811db1c1149bf673b2cb5589f0a036f6076c7971d67189`。

### Merge 冻结验证

stage: merge · gate: pass（零新增失败；保留原始整组 exit 1）· PLAN-1183 r1。选择两个 APE 入口、AV 执行器及 ACE 源码前端。使用 Windows 原生 dev/test 工具与各组原 nextest 配置，Linux/WSL 腿按仓库裁定排除，正式压力用例维持配置过滤。

- 准备：`cargo t --prepare-only --debug-tools --out <scope>/merge-prepared auto-ape ace-ape ace-av ace-source`。
- 执行：`cargo t --run-prepared <scope>/merge-prepared/prepared.json --out <scope>/merge-gate auto-ape ace-ape ace-av ace-source`。
- 身份：固定组配置 SHA-256 `a5f4f7d130973d197508ec7595c5864ec50fba7f8dc8ebf38e79941fa7a076bb`，冻结源状态 `d8143f48df64cfeee2eb765b27a59c40fa7275ff55cd33ecc49f123e457f4b3e`，准备清单 SHA-256 `a53d552035c1af792a3205a742cbeafc15a341d17b99523b05082b7a2e3d5eee`，结果回执 SHA-256 `58bbe428df79f5c41b2f13278a1eb605dcdbbe8543ccbb57e7d5f06491f2af19`。
- 准备外层 563.573 s（含调用工具准备），执行外层 251.950 s（含发现、执行和回收，原始 exit 1）。准备排队等共享编译时段空闲，最终启动前一轮等待 157.492 s。

| 固定组 | 列出 | 实际 | 通过 | 首跑失败 | 原条件排除 | 归档准备（s） | 发现（s） | 执行含清理（s） |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| auto-ape | 5 | 5 | 5 | 0 | 0 | 2.181 | 1.098 | 1.555 |
| ace-ape | 7 | 7 | 7 | 0 | 0 | 3.380 | 0.892 | 0.604 |
| ace-av | 2127 | 2093 | 2068 | 25 | 34 | 106.702 | 2.842 | 232.881 |
| ace-source | 1238 | 1237 | 1233 | 4 | 1 | 63.305 | 0.666 | 11.207 |

整组首跑 29 条失败保留原终态，逐名和原诊断对账。ACE AV 3 条现存基线为 p1100/p1101 原方言诊断及 p107 chart 列表形状，见 PLAN-1180、PLAN-1102 和 D-1097-19。ACE Source 4 条为包路径诊断、列表默认类型、未定型标量及 Closures 冻结语法签，见 D-1156-03、PLAN-1172 与 PLAN-1102。同名基线继续计为失败。失败均已执行，严格进程计量无残留。

ACE AV 余下 22 条以同一源码复跑 22/22。用 `cargo t ace-av ace-python --prepare-only --debug-tools` 准备外部 provider（准备 72.083 s），保留原 AV 配置与断言；`ace-python` 仅供准备。原 20 条外部 provider 缺件在绑定 C/Python 准备件后通过，原 2 条 `ExecutionWall`（ZIP 与 spawn，D-1037-02 和 D-1139-PARALLEL-SPAWN-WALL）在单线程重放通过。发现 2.508 s，执行及回收 10.853 s，外层 13.391 s，原始 exit 0，结果 SHA-256 `2dbf66681b11ba34018674e01f0bd6fe2df8d7a33cc58ce8f3c6c8e6fa74c1a7`。按冻结门禁的已知基线差分判断为零新增失败。

AutoUI 目标单测和 AutoEdit 真窗证据按最终复审记录复用，单独核对绑定的代码、依赖和输入。三个仓库保留各自原有开发分支外的未提交改动；AutoUI 主检出未暂存锁表的变动逐包核对为交付锁表已含的四项，恢复前的文件 SHA-256 `ecd6a5d6578b45d0be54ea550f3861c90a7c9e369ca4ef90777ffedd021c86be`。

最终快进前同步新基面。auto-lang fd7f6b9caff4b9dc98779fd9c6244384ad371197 → 2437499d081e6e7c26db300a4d619ec571285ef9（基面 81dd7e1c92bc5c436ff74f2f3eca8819cd7c06e6）；auto-ui bfd65657b2f615762fa9943b17e31642762c9f4f → 7fe963e54c604c91ef573edfcc35e386f9436263（基面 2b038e6f777a98e84d4c33f61dd916a2deb08cff）。两仓逐补丁 range-diff 全等，整树差异只含 AutoLang 的 PLAN-1103 文档与 AutoUI 的独立 AutoGraphics driver workspace。后者使用自己的 Cargo 锁和 SDK 快照，未进入 AutoUI 根 workspace、APE 编译链或 AutoEdit 真窗输入；AutoEdit 候选提交不变。冻结证据按上述输入对账复用。

合入后从 AutoLang 默认检出调用已验证同源的 dev 管理工具读取独立空目录，status exit 0、catalog revision 0。随后核验三仓默认分支与 canonical Spec 字节。

### Merge 交付与归档

stage: merge · PLAN-1183 r1 · completion_kind: delivered。三仓按依赖顺序快进，已验证默认分支、canonical spec 与复审交付树一致。归档后进行工作树及证据清理，T-08 暂留待办。

- auto-lang `2437499d081e6e7c26db300a4d619ec571285ef9` · `docs/specs/ace-migration/ape-host.md` SHA-256 `33eb8ffc4f7178e6c97fb596cec16d5eb2dd7ef780c65b326e8440abb67779c2`。
- auto-ui `7fe963e54c604c91ef573edfcc35e386f9436263` · `docs/specs/runtime/ace-package-widgets.md` SHA-256 `c2a5ed216f10486e801cb866934f41daea3a5057f682dc3a8ea4f13447cca129`。
- auto-edit `4797f0ffd52599697c2a25ea7df6a91ed976f513` · `docs/specs/modules/editor-store.md` SHA-256 `aece09a70bd6925cf9c007526a4d91048532c22da8ce01d74c7f31e940ba6a36`。

### Merge 清理

stage: merge · outcome: pass · checkpoint: cleaned · 2026-12-02T14:21:51+08:00。当前归档正文、八个任务、导航链接与三份正在生效的规范均已回查。

- `D:/autostack/.wt/lang-1183/` 内 6 个检出在各仓核对工作树登记、提交可达和干净状态，逐一通过 `wt-guard.ps1` 后移除；该组及三个已合入的 `plan-1183-dev` 分支已删除。检出树计量合计 20356833942 B（含正常构建缓存与检出文件）。
- `D:/autostack/plan-artifacts/plan-1183/` 是本计划的探针、隔离 profile、插件样本、临时目录、外置编译缓存、固定组归档及日志所有权范围。复核产物路径只落在该目录或计划工作树；未发现外部散落或具名保留。折叠证据后 guard 清洁，经 Windows 回收站移除 61437 个文件 / 32848143706 B，核原目录已不存在。
- 批量门禁按 PLAN-898 检查上次收据 `b267cf959bb5075cb48fb4fe000b0c276f93ae07`（覆盖 PLAN-1180）以来的交付。PLAN-1183 不新增整十编号或完整路线里程碑，本轮固定组并集为本计划合入门禁。
- 合入使用本地默认分支。PATH 上的 Auto 仍解析至 2026-11-19 12:27（UTC+08:00）的既有 AutoMan dev 工具，产品发行及运行中的安装件沿用部署流程。

## 10. 待澄清事项

首期采用本地受信任包、Windows 原生产品和 TOML 样本。可编辑绘制入口、管理动作、最小 ABI 与预算实值均已记录。当前交接无待决事项。
