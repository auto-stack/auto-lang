---
plan_id: PLAN-1201
status: drafting
feature_name: APE 浏览器资源宿主与 Auto／ABC 验证
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 0
total_steps: 6
supersedes_spec_components: [docs/specs/ace-migration/ape-host.md]
new_spec_components: []
touched_goals: []
affects: [ace-migration, auto-ui]
---

# PLAN-1201 · APE 浏览器资源宿主与 Auto／ABC 验证

## 0. 变更摘要

在真实浏览器的 AutoUI CodeMirror 控件接入首期 TOML 资源包，再分别验证 Auto 源码和 ABC 的浏览器本地执行可行性。 见 [APE 交付路线](../design/strategy/ape-delivery-roadmap.md) 与 [Design 70](../design/70-auto-plugin-engine.md)。

## 1. 目标

浏览器实际使用 `editor.syntax/v1` 的资源清单、UTF-8 token 及代次合同。资源按需请求，更新和卸载不丢编辑状态。源码与 ABC 分别给出实际透传、可运行或受实现与授权阻塞的可复核结论。

## 2. 架构方案

浏览器宿主只读取绑定当前来源的已安装目录映射和资源文件。资源在有界客户端执行路径内计算 token，经 UTF-8 到 CodeMirror 文档索引的转换后绘制。为源码与 ABC 分别探测浏览器执行入口，记录编译及验证位置、运行计数、取消和权限。

## 3. 技术栈

Auto/Atom、Rust 端宿主合同、AutoUI Vue/CodeMirror、Playwright 真实浏览器。代码载荷走已经验证的浏览器后端候选，T-04 固定。

## 4. 需求分析与背景调查

用户于 2026-12-03 要求规划首期后的路线。本次范围为草案编制和路线登记。实施候选仓为 auto-lang `6f0a245040`、auto-ui `f6bcf6fb`。开工重新核对实际基面及仓内规约。

[PLAN-1183 归档](archive/1183-ape-autoedit-syntax.md) 交付了 A、B 两阶段。[APE 宿主规范](../specs/ace-migration/ape-host.md) 记录包、版本事务和 ABI。

| 已核入口 | 当前事实 |
|---|---|
| [Vue 的 checked code_editor](../../../auto-ui/crates/auto-ui-runtime/src/ui/ace_package_sfc/checked_widget_view.js) | 已有 CodeMirror/editorBridge。资源消费与版本映射是新增。 |
| [AutoUI 浏览器宿主合同](../../../auto-ui/docs/specs/runtime/ace-package-widgets.md) | 记录 Web 检查版控件与编辑生命周期。 |
| [APE 托管入口](../../crates/auto-ape/src/av.rs) | 首期桌面 AV ABI 与代码预算，浏览器端入口需独立取证。 |

## 5. 详细设计

- 按来源与宿主目录区分有效包，重用首期同一发行件身份。启动不请求载荷，首次文件命中才请求并准备一次。同语言并发复用，候选校验、发布、回滚、撤销均按代，旧结果与旧修订拒绝。
- 浏览器控件使用 UTF-16 文档索引，宿主界面保持 UTF-8 半开区间合同。用非 BMP、组合字符、CRLF 和编辑后偏移验证换算。当前资源上限沿首期约束，浏览器侧固定请求与任务过期诊断。
- 资源真窗通过后，对源码与 ABC 用同一份函数和 UTF-8 金样分别启动隔离探针。仅当在浏览器发生编译/校验及真实执行、预算或取消可观察时登记该条可用。缺少入口时保留证据和所需后端工作。第三方代码启用依赖发布者与权限计划，源码编译与 ABC 分别记录。

### 规范增量

| delta_id | 变更 | 目标规范 | 当前 → 交付后 | 理由 | 验收 |
|---|---|---|---|---|---|
| SD-01 | modify | auto-lang `docs/specs/ace-migration/ape-host.md` | Windows → 浏览器资源支持与代码载荷实测状态 | 统一扩展点、浏览器能力声明 | AC-01～03 |
| SD-02 | modify | auto-ui `docs/specs/runtime/ace-package-widgets.md` | CodeMirror → APE 资源映射和编辑连续性 | 固定双坐标和 CSS 可见性 | AC-01、AC-02 |

## 6. 测试设计

下表为待执行的实施验证，owner_stage 为 work。T-01 冻结现有输入、预期及执行口径。新增探针由有关实现任务提供，尚未执行。

| 用例 / AC | 输入与观察结果 | 验证入口 |
|---|---|---|
| V-01 / AC-01 浏览器资源按需请求与绘制 | 空页和 TXT 零载荷请求，两个 TOML 共一次准备。对包含代理对、组合字符、CRLF 的样本观察选区和真实着色。 | Playwright 驱动真实 CodeMirror。T-03 提供网络及 DOM 色段双 oracle。 |
| V-02 / AC-02 浏览器更换与撤销 | 在用户编辑中更新、回滚、卸载并延迟旧请求，区间与当前文本关联，保留选区/撤销，坏候选保旧。 | 源码控制目录切代和浏览器 UI，不重载整个页面。 |
| V-03 / AC-03 源码与 ABC 分别形成可执行结论 | 记录代码工件、前端编译次数、浏览器调用计数、UTF-8 金样和预算错误。ABC 可用时独立发行并证源码编译 0 次。任一路径缺失时给出实际准备/装载结果与待补前置。 | T-04 以真实浏览器和两套单独载荷运行探针。 |

固定组和产品验证按实际改动确定。AutoUI 选受影响 Vue/ACE widget 与 Playwright 场景。若 AutoLang 仅新增浏览器侧消费而核心代码无改动，复用首期合同证据。修改包侧跑 `cargo t auto-ape ace-ape`，触及 ABC/执行器再补 `ace-artifacts ace-av`。 Windows 验证按仓规排除 Linux/WSL。独立复审取同组冻结提交。合入按仓规完成冻结后的受影响组并集，已绑定原输入的有效证据按规定复用。

## 7. 验收标准

| ID | owner_stage | 完成条件 |
|---|---|---|
| AC-01 | work | 浏览器资源按需请求与绘制。V-01 的正例、负控及实际入口结果均记录。 |
| AC-02 | work | 浏览器更换与撤销。V-02 的正例、负控及实际入口结果均记录。 |
| AC-03 | work | 源码与 ABC 分别形成可执行结论。V-03 的正例、负控及实际入口结果均记录。 |
| AC-04 | review | 独立复核冻结提交、验收入口、负控、范围和 SD-01 起的规范增量，以可复现实证给出结论。 |
| AC-05 | merge | 固定组门禁、跨仓消费身份和规范落地有收据。交付归档与工作树、暂存清理完成。 |

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1201/{auto-lang,auto-ui}` 和分支 `plan-1201-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1201/`，开工登记。

首期 A、B 均已交付。T-01 可并行启动，选择现有 CodeMirror 产品化入口、复用 PLAN-1183 TOML 包和统一 Unicode 金样。未交付的浏览器代码路径单独验证。

- [ ] T-01 冻结浏览器产品入口与字节金样
  - owner_stage `work`。AC-01、AC-02。确认实际 CodeMirror 生命周期、来源隔离、离线受支持条件与资源上限。

- [ ] T-02 接入未选零读和版本映射
  - owner_stage `work`。依赖 T-01，AC-01、AC-02，实现资源路径、偏移和迟到结果判定。

- [ ] T-03 在真实浏览器验收资源
  - owner_stage `work`。依赖 T-02，AC-01、AC-02，运行 Playwright 网络及实际绘制探针。

- [ ] T-04 分别探测源码与 ABC 执行
  - owner_stage `work`。依赖 T-03 和首期 B，AC-03。核已有浏览器 backend。可用路径执行同一金样及负控，其余登记必要后续。

- [ ] T-05 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。

- [ ] T-06 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。

## 9. 复审记录

stage: new · PLAN-1201 r1 · outcome: pass（草案交接） · next: work（T-01，确认实施后）。新增 T-01～T-06、AC-01～AC-05。验收和复审结果待执行。

## 10. 待澄清事项

T-01 固定真实消费者和同源目录入口。T-04 要求分别归因可行性与授权状态，浏览器发布第三方代码另由信任合同约束。
