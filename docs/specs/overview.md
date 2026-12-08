# Auto-Lang Monorepo 全局总览

> **用途**：`/auto-plan:new` Step 2 的取材源——新计划的需求分析从这里获得项目现状背景。
> 维护：merge 时如有结构性变化（新模块/crate/状态翻转）须更新（规约 §4）。
> 更新：2026-09-04（PLAN-543 仓库级 current-state rebaseline）

**一句话**：Auto 语言——AI 原生的多目标（VM/C/Rust/TS/Python）脚本与 UI 语言，
"脚本开发 → 转译发布"双形态，配套 AutoUI 跨端 UI 与桌面生态。

---

## 仓库地图

### 语言核心与基础库（crates/，workspace 成员）

| crate | 职责 | 状态 |
|---|---|---|
| [auto-lang](auto-lang/project.md) | 语言核心：lexer/parser/typeck/infer/ownership/comptime/VM execution/trans/ui/mcp（本快照约 528 个 Rust src 文件，九模块见下；数量后续改由 Generated Catalog 提供） | active |
| [auto-diagnostics](auto-diagnostics/project.md) | 通用诊断基础（PLAN-793 起）：AutoError 聚合+各族诊断+attach_source/格式化单一实现（同族先例 auto-lex，PLAN-789 词法外置）；闭包零 auto-lang/AST/UI | active |
| [auto-media-core](auto-media-core/project.md) | renderer-neutral 媒体单源（PLAN-811 起）：image_pipeline（资产/registry/缓存/worker/会话）+ media_service（索引/Range 规则），VM 17 native/HTTP/Vue 生成/Rust merged/Iced 共享同机制；闭包零 auto-lang/VM/UI/Man/iced | active |
| [auto-val](auto-val/project.md) | 运行时 Value/Node 值体系（含 serde 双向、nano_value） | active |
| [auto-atom](auto-atom/project.md) | Atom 静态数据结构与解析器 | active |
| [auto-test-case](auto-test-case/project.md) | TestCase 协议核心（autolang.case/1 合同/身份/比较/报告；adapters 在 auto-lang 侧，Design 35 A pilot） | active |
| [auto-macros](auto-macros/project.md) | 过程宏 `value!`（AutoLang 语法→Value） | active |
| [a2r-std](a2r-std/project.md) | a2r 转译产物的 Rust 运行时库（http/json/task/str…） | active |
| [stdlib](stdlib/project.md) | `.at` 写的语言标准库（auto/aura/c/collections/may/result） | active |
| [aavm](aavm/project.md) | 自举实验：`auto/` 目录用 .at 实现编译器（plans 429–434/447/495/511 系列；511 增 struct/全局/补缺/use 模块化） | experimental |

### 工具链（crates/）

| crate | 职责 | 状态 |
|---|---|---|
| [auto](auto-cli/project.md)（目录 auto-cli spec） | `auto` CLI 主入口（run/ui/vue/block/docs…） | active |
| [auto-man](auto-man/project.md) | 包管理器/构建调度/工程导出/各前端生态集成 | active |
| [auto-gen](auto-gen/project.md) | AutoGen：Auto 数据/可执行模板 adapter + legacy 兼容门面（PLAN-791 起编排/guard 委托 auto-gen-core） | active |
| [auto-generation-core](auto-api-gen/project.md) | HTTP与非HTTP生成共用的受限四模块载体；函数清单与单源边界见生成规范（PLAN-890） | active |
| [auto-gen-core](auto-gen-core/project.md) | 无解释器生成核心（guard/输出编排/通用错误/生成报告；闭包零 auto-lang） | active |
| [auto-package-lock](package-lock/project.md) | pac.lock 模型/codec/校验核心（PLAN-795 起 auto-man 锁门面委托；闭包零 auto-lang） | active |
| [auto-lsp](auto-lsp/project.md) | LSP 服务器（补全/诊断/hover/跳转/semantic tokens） | active |
| [auto-vm](auto-vm/project.md) | AutoVM 辅助 CLI（dump_code） | active |
| [auto-cache](auto-cache/project.md) | 全局构建缓存（sqlite/指纹/GC/sandbox/shim 管线） | active |
| [auto-semantics](auto-semantics/project.md) | AC 语义元信息/有限推导探针（PLAN-796；contract/core/probe，783 store 消费） | experimental |
| [auto-cte](auto-cte/project.md) | AV 驱动的有限 CTE 查询与冻结缓存闭环（PLAN-817；experimental/ace 独立 workspace：真实 AV 标量查询→冻结 envelope→consumer 回灌；正式 recipe cte/scalar-query-v1） | experimental |
| [auto-bindgen](auto-bindgen/project.md) | C FFI 头文件清单生成 | active |
| [shim-metadata](shim-metadata/project.md) | rustdoc 元信息→FFI shim 包生成（Plan 430 管线） | active |
| [a2r-actor-tests](a2r-actor-tests/project.md) | actor 行为 parity 慢测试（转译→编译→对拍 VM） | test-only |

### UI/Web 生态

| 资源 | 职责 | 状态 |
|---|---|---|
| [auto-web](auto-web/project.md) | 独立兄弟Web领域owner；Core中立宿主、HTTP/共享生成边界及四仓交付见指针（PLAN-890） | active |
| [auto-playground](auto-playground/project.md) | Playground Web API 服务（axum+ws+前端） | active |
| [packages/](../design/autoui/examples-app-track.md) | 4 个 JS 包：@auto-ui/widgets、forge-ui、lab-ui、playground-vue | active |
| [blueprint/](blueprint/project.md) | Blueprint 蓝图包（Design 17；六问契约+三通道消费） | active |
| [website/](website/project.md) | 文档站点 + 8 本书籍 + playground 页 | active |
| [autoui-skill](autoui-skill/project.md) | AI agent 技能包（AutoUI 项目生成契约 C1–C9；PLAN-844 后资产单源于 auto-man 仓） | active |

### 外围与实验

| 资源 | 职责 | 状态 |
|---|---|---|
| [parity/](parity/project.md) | 独立 workspace：三后端行为一致性验证（30+ 库语料） | active |
| [auto-hir](auto-hir/project.md) | core-i32 profile 类型化 HIR：Schema-bound Atom 文本 → 绑定 → 语义校验 → CheckedModule（PLAN-741 首个闭环；实验原型，非 v0.5 parser/VM 替代） | experimental |
| [auto-syntax](auto-syntax/project.md) | Atom 语法实验（PLAN-787 起）：增量词法+无损 CST+双 profile 配置驱动语法服务（experimental/ace 独立 workspace；A01/A02/A03 真实生产者接入 783 store） | experimental |
| [auto-ac](auto-ac/project.md) | AC 原生 AOT：Checked HIR →共享MIR→CLIF/COFF→PE（Windows x64；旧五域与PLAN-889显式集合/变体源码、owned资源/真函数增量；完整语言/typed宽入口与自举仍open） | experimental |
| [auto-acc](auto-acc/project.md) | ACC 自举目标态合同：主体清单（adapt/reference/新建分层）+ 能力现状四态（required/implemented/unknown/not-required）+ Gen1–3 代际判据（PLAN-743 盘点；合同未冻结，实施计划按节认领） | planned |
| [auto-graphics](auto-graphics/project.md) | AutoGraphics 原型（PLAN-829/830）：AGP 独立 wgpu workspace——双冻结游戏 bit-exact 原型与十探针矩阵；830 增加可组合 Surface/Portal（UI→3D→UI、3D→UI→2D 双向嵌套、离屏 iced 合成、共享多挂载、捕获/唯一焦点/三态取消、真实 caret OS IME、全 adapter 同设备归属、真实上传/owned 内存计量）；**代码在 `autographics-dev` 集成分支不进 master**（2026-10-22 裁定，待 814/815/816 系迁移完成议合），master 侧仅知识文档；I1–I3 生产集成 pending | experimental |
| [auto-cosmic](auto-cosmic/project.md) | COSMIC 桌面复刻实验（4 子 crate，Linux 向）+ **Smithay 合成宿主线**（509 起：host-smithay crate，smithay 0.7.0 路线 B——桌面协议宿主消费帧，宿主无 iced；骨架+shell 首帧已落地） | active（509 线内） |
| examples/ | 51 项示例（ui 应用轨道 0xx 系列/godot/http/charts gallery…） | active |
| docs/schema/ | `aura.at`——AURA 内置组件唯一声明源（Plan 435） | active |
| test/ | 特性 fixture、fixtures/plan446 历史语料、auto 语言单测与 runners/*.at 总入口（PLAN-761 归并） | active |
| scripts/tools/ scripts/deploy/ | fstr/Tailwind/截图差分/shadcn 工具及 native-fixture；HTTP/Playground 部署模板（PLAN-761 归并） | 辅助 |
| [ros2-sdk](ros2-sdk/project.md) | Auto ROS 2 SDK 平台矩阵、Linux ACE 事件/视图/`dlopen` 接缝、通用 `DP-01..08` 预算与官方示例有限输入契约（`(plan-1007)` 沉淀，产品仓 `auto-ros2` 待建） | experimental |

### 孤儿与废弃（勿新增依赖，待处置）

> PLAN-844 T-05（2026-10-28）处置记录：`crates/auto-xml`、`crates/auto-lang-macros`、
> `crates/ac-examples` 已删除（零消费者审定见
> [844 合同基线](../plans/attachments/844/contract-baseline.md)§3）；根 `auto-shell/`
> 与 `crates/Cargo.lock` 此前已消失，清单行一并移除。

- `packages/aavm/lib-legacy/`：自举库旧版，**活跃载荷**——auto-playground
  PLAN-752 以 `prepend_lib` 消费其 bootstrap（routes/run.rs），不是废码、勿删。

---


### UI 领域模型与 Core 边界（PLAN-841）

[UI domain model](ui-domain-model/project.md) 由独立 auto-ui 的 dialect 包拥有；语言 AST/词法/Parser API 只保通用模型和中立端口，UI 经校验/lowering 进入生成与执行。迁移支持、codec/生命周期及来源见 [PLAN-841](../plans/archive/841-ui-domain-ast-token-lowering-finalization.md)。

## auto-lang 九模块状态（详见各 module spec）

| 模块 | 职责 | 近期演进（plans） |
|---|---|---|
| frontend | lexer/token/parser/AST/dialect/resolver/宏 | 448 语法改进、442 跨平台闭包 |
| types | infer/typeck/ownership/trait_checker | 453 W5 ext impl 库方法 |
| comptime | 编译期求值 | 稳定 |
| interpreter | VM-based execution facade（旧 TreeWalker/evaluator 已移除） | 公共执行统一走 AutoVM；module rebaseline 已完成（PLAN-546，2026-09-07） |
| vm | AutoVM：abt/codegen/engine/debugger/ffi/generic | 446 渲染后端薄弱点清偿、466 测试提速 |
| trans | 转译后端：C/Rust/JS/TS/Python/GDScript/r2a | 400/415 a2r 深化、417/427 parity 修复线 |
| runtime | runtime/scope/session/libs/ffi | 442 平台桥 natives |
| ui | aura/ + ui/（渲染/编辑器/主题）+ 桌面运行时（session/wm/VirtualWindow）+ ui_gen/ + a2ui/ | 桌面基础与后续多轮 parity/UX 计划已落地；当前变化以 module spec 和 active Plan 为准 |
| mcp | MCP server 集成 | 稳定 |

## 活跃开发线（2026-09-07 快照）

1. **AAVM/self-host**：PLAN-532 已折返归档（2026-09-06，塔顶自举终点，GOAL-017 达成）；
   Rust compiler 仍是 canonical reference，`packages/aavm/lib/` 为 active experimental
   implementation（知识沉淀在 [aavm/project.md](aavm/project.md)）。
2. **VM/AutoUI reactive runtime**：PLAN-536 已折返归档（2026-09-05，反应性修复批）；
   桌面基础、launcher、virtual desktop 和多轮 parity/UX 计划已落地。
3. **多目标与生态**：a2r/parity、LSP、Playground、标准库与示例继续按各 module spec 演进。
4. 并行任务变化频繁，不再在本页复制全部 active Plan；权威状态以 `docs/plans/` frontmatter
   和 `git worktree list` 为准。九模块 spec 已于 2026-09-07 经 PLAN-546 代码证据
   rebaseline（报告：[module-spec-rebaseline-2026-09-04](../reports/module-spec-rebaseline-2026-09-04.md)）。

## 入口索引

- 全局索引：[INDEX.md](INDEX.md)（脚本生成）
- 目标账本：[goals.md](goals.md)
- 技术债：[docs/plans/KNOWN-DEBT-AND-RISKS.md](../plans/KNOWN-DEBT-AND-RISKS.md)
- 计划状态审计：[docs/plans/archive/plans-status-audit-2026-08-20.md](../plans/archive/plans-status-audit-2026-08-20.md)（2026-09-01 起接任审计 = [Plan 513](../plans/archive/513-repo-integration-cleanup.md) 需求分析总表）
- 设计文档：[docs/design/00-intro.md](../design/00-intro.md)
- 知识库生命周期：[Design 27](../design/27-knowledge-base-lifecycle.md)
- 仓库布局与临时资产规则：[repository-layout](design/repository-layout.md)（PLAN-761）
- 开发范式：[docs/specs/README.md](README.md)（v2.1 兼容期）+ [Design 26](../design/autoplan-spec-ledger.md)

AutoGraphics 实验增量（PLAN-833）：[真实 Auto source driver](auto-graphics/auto-source-driver.md) 已交付 autographics-dev；I1 仅首片，Auto Squash 与生产 I2/I3/Shader/CAP 仍 pending。

AutoGraphics当前实验增量（PLAN-834）：[Auto 3D game profile](auto-graphics/auto-3d-game-profile.md)与既有Auto Breakout共同完成I1原双游戏分母；源码仅autographics-dev。早期829/830/833行是其阶段历史，I2/I3、生产迁移与Shader/CAP继续pending。

PLAN-835：[场景文档](auto-graphics/scene-document.md)与[创作会话](auto-graphics/authoring-session.md)完成独立有限保存/撤销/真实Auto预览实验；源码仅autographics-dev，生产AutoUI/RQHost/Forge I2/I3仍pending。

PLAN-836 extends the independent graphics experiment with [finite viewport picking and translation](auto-graphics/viewport-interaction.md); source remains on autographics-dev and production AutoUI/RQHost/Forge I2/I3 remain pending.

PLAN-837 extends the independent graphics experiment with [finite scene hierarchy](auto-graphics/scene-hierarchy.md), real Auto profile4 and v2 authoring persistence; production AutoUI/RQHost/Forge I2/I3 remain pending.

PLAN-838 adds [bounded static GLB scene assets](auto-graphics/scene-assets.md), real Auto profile5 and portable schema3 resource closure to the independent graphics experiment; source remains autographics-dev and production I2/I3 remain pending.

PLAN-839 adds [finite scene play sessions](auto-graphics/scene-play-session.md): real retained Auto profile6 runs the accepted editable scene with fixed ticks, focused input, Pause/Step and Stop restoration. Schema3 and original dual-game denominator remain; source only autographics-dev, production I2/I3 pending.

PLAN-840 adds [finite user behavior](auto-graphics/behavior-api.md) and corrected pure-SDK dependency scanning. Source-only portable business scripts run in the actual Auto VM on one experimental runner; production I2/I3 remain pending.

Provenance: [PLAN-840](../plans/archive/840-autographics-public-behavior-api-and-user-scripts.md), [affected final review](../plans/attachments/840/review-r2/review.md), [complete merge receipt](../plans/attachments/840/merge-r1/receipt.md). Graphics source: autographics-dev. Production I2/I3 remain pending.

PLAN-845 adds [finite bound behavior projects](auto-graphics/behavior-project.md): scene4 accepted source/roles and portable complete closure on the experimental runner. Production I2/I3 remain pending.

PLAN-846 adds the experimental [finite spatial-query profile](auto-graphics/spatial-query-profile.md), explicit v2 alongside v1, and a scoped upstream nonfinite value correction; production I2/I3 remain pending.

PLAN-848 adds the experimental [finite segment-query profile](auto-graphics/segment-query-profile.md) on autographics-dev; master retains knowledge only, production I2/I3 remain pending.

PLAN-849 adds experimental [finite swept-AABB queries](auto-graphics/swept-aabb-profile.md), explicit behavior/4 and portable Auto stop/clearance examples on autographics-dev. Original limits/denominator remain; production I2/I3 remain pending.

PLAN-863 adds experimental [typed host console](auto-av/host-import-and-console.md) and [console source profile](auto-ac/source-console-output.md), with exact parent-side byte observations. Product defaults and peer coverage gaps remain unchanged.
