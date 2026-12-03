---
plan_id: PLAN-1197
status: drafting
feature_name: APE 多语言与 Tree-sitter 本地包迁移
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 0
total_steps: 5
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui, auto-edit]
---

# PLAN-1197 · APE 多语言与 Tree-sitter 本地包迁移

## 0. 变更摘要

把 JSON 和 Python 的 Tree-sitter 查询从 AutoUI 静态表迁入两个独立的本地 APE 语言包，在 Windows AutoEdit 实际编辑区证明按需选择、对拍与卸载。 见 [APE 交付路线](../design/strategy/ape-delivery-roadmap.md) 与 [Design 70](../design/70-auto-plugin-engine.md)。

## 1. 目标

每个普通文档只激活命中的语言包，同语言两个标签页复用同代配置。用单独下载之外的本地发行样本收量。AutoEdit 既有供⑭的 RQHost 落地和发行门由产品线确认后才进入产品集成排程，默认 ts-off/ts-on 与原生 parser 出货方式另行审批。

## 2. 架构方案

APE 管目录、代次、摘要和包选择。AutoUI 负责已有宿主内置 parser、query 编译、解析树及主题渲染。AutoEdit 保留文件状态、后缀选择与 plain 大文件优先级。候选从受信本地目录提供查询和 parser 身份声明，单独绑定已链接的 parser 与 ABI。

## 3. 技术栈

Rust、Auto/Atom、Tree-sitter、AutoUI 原生 code_editor、AutoEdit desktop_mcp。

## 4. 需求分析与背景调查

用户于 2026-12-03 要求规划首期后的路线。本次范围为草案编制和路线登记。实施候选仓为 auto-lang `6f0a245040`、auto-ui `f6bcf6fb`、auto-edit `dcf2fad`。开工重新核对实际基面及仓内规约。

[PLAN-1183 归档](archive/1183-ape-autoedit-syntax.md) 交付了 A、B 两阶段。[APE 宿主规范](../specs/ace-migration/ape-host.md) 记录包、版本事务和 ABI。

| 已核入口 | 当前事实 |
|---|---|
| [AutoUI Tree-sitter 静态路由和增量状态](../../../auto-ui/crates/auto-ui-runtime/src/ui/code_editor/core/treesitter.rs) | 实见 JSON 路由、Python 路由、缓存和原测试。目前 parser 函数指针与内置 query 在同一静态表。 |
| [AutoEdit 后缀与 plain 判定](../../../auto-edit/specs/auto-edit/src/front/editor_store.at) | 首期仅映射 TOML。大文件与加载前状态走既有策略。 |
| [AutoEdit 供⑭](../../../auto-edit/docs/upstream/2026-09-m4-perf-unblock-supply.md) | 用户裁定绑定 RQHost 渲染拓扑与发行体积门。T-01 登记产品入口及可做阶段。确认前只做纸面盘点。 |
| [历史 P0 语料](../specs/auto-lang/ui/design/treesitter-highlight-survey.md) | 保留既有高亮语言、错误恢复与增量编辑的 oracle。 |

## 5. 详细设计

- 先核准原生窗口的现行 Tree-sitter 路径，固定 JSON（结构简单）和 Python（包含缩进、字符串与注释）两种静态金样。对齐独立手写 UTF-8 探针及既有 query 输出，包括中英文、错误恢复和连续编辑。跨行/主题映射差异须明确归因。
- 资源适配器沿 `editor.syntax/v1` 输出标准 token。包解析前核清单、内容摘要、宿主 parser ID 和 ABI，编译查询及配置由工作线程持有。以文档修订与包代次接收结果。T-01 以首期 128 KiB / 4096 token 作编辑输入起点，单独明确查询大小、解析深度成本、超限诊断和工作量边界。
- 切断包或 query 无效时回到现有基础着色。坏候选保留上一可用版。记录候选包安装字节、查询编译时间、首次可见、重复命中、卸载后活动解析配置及无关语言的准备计数。已链接 parser 的原生二进制体积单列。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | 字面量资源 → 增补本地 query 资源和宿主 parser 身份/预算 | 与原生 parser 发行解耦 | AC-01～03 |
| SD-02 | modify | auto-ui `docs/specs/runtime/ace-package-widgets.md` | 原生高亮 → 多语言选择、查询缓存与回退 | 规定绘制和资源归属 | AC-01～03 |
| SD-03 | modify | auto-edit `docs/specs/modules/editor-store.md` | TOML 路由 → 本地语言包的已验产品状态 | 固定 plain 优先和离线回退 | AC-01、AC-03 |

## 6. 测试设计

下表为待执行的实施验证，owner_stage 为 work。T-01 冻结现有输入、预期及执行口径。新增探针由有关实现任务提供，尚未执行。

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 JSON、Python 各自独立选择与迟加载 | 空目录启动→开 TXT→开相同后缀两个文档→开另一语言及超过阈值的文件，核目录和载荷读取计数。仅所选语言各准备一次，plain 不读载荷。 | 在隔离 Windows AutoEdit 真窗，通过 T-03 扩充现有 `ape_highlight.py`。 |
| V-02 / AC-02 真窗着色与原静态实现对拍 | 按原语料与手写字节金样核注释、字符串、关键词、错误恢复、编辑后的区间。慢旧代结果在更新后不可见。 | 复用 AutoUI `treesitter.rs` 的 fixtures 及独立静态基线，另外读取实际着色。 |
| V-03 / AC-03 生命周期与测量 | 错误 parser ID、损坏 query、离线且缺包、更新/回滚/卸载。可继续编辑，失败不换代，卸载无活跃配置。每包记录字节、首载和复用时间。 | 真实管理入口及窗口，含未安装控制和合法包。 |

固定组和产品验证按实际改动确定。`cargo t auto-ape ace-ape`。AutoUI 按 `ui::code_editor::core::treesitter::tests` 和 `ui::code_editor::core::ape::tests` 验证。AutoEdit Windows 原生窗口。 Windows 验证按仓规排除 Linux/WSL。独立复审取同组冻结提交。合入按仓规完成冻结后的受影响组并集，已绑定原输入的有效证据按规定复用。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | JSON、Python 各自独立选择与迟加载。V-01 的正例、负控及实际入口结果均记录。 |
| AC-02 | work | 真窗着色与原静态实现对拍。V-02 的正例、负控及实际入口结果均记录。 |
| AC-03 | work | 生命周期与测量。V-03 的正例、负控及实际入口结果均记录。 |
| AC-04 | review | 独立复核冻结提交、验收入口、负控、范围和 SD-01 起的规范增量，以可复现实证给出结论。 |
| AC-05 | merge | 固定组门禁、跨仓消费身份和规范落地有收据。交付归档与工作树、暂存清理完成。 |

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1197/{auto-lang,auto-ui,auto-edit}` 和分支 `plan-1197-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1197/`，开工登记。

首期 A 已交付。首个执行任务 T-01 核对 AutoEdit 供⑭的产品触发条件和测试入口，记录 parser/query/ABI、许可、测量口径和回退来源。

- [ ] T-01 固定两种语法与产品条件
  - owner_stage `work`。AC-01、AC-02。盘点实际 parser、query、许可、RQHost 条件与尺寸测量，起草基线金样。

- [ ] T-02 接入本地查询与 parser 准入
  - owner_stage `work`。依赖 T-01 且产品条件已满足。AC-01、AC-02，保留现有 parser，按语言键/ABI 准备并接到原生编辑适配器。

- [ ] T-03 接入产品并执行对拍
  - owner_stage `work`。依赖 T-02。AC-01～03，扩充现有真窗探针验证生命周期、采集测量。

- [ ] T-04 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。

- [ ] T-05 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。

## 9. 复审记录

stage: new · PLAN-1197 r1 · outcome: pass（草案交接） · next: work（T-01，确认实施后）。新增 T-01～T-05、AC-01～AC-05。验收和复审结果待执行。

## 10. 待澄清事项

T-01 核供⑭是否现已触发，以及在这一批可验证哪种真实产品入口。首批用内置 parser 作准入边界。原生 DLL 的发行和安全另立合同。
