---
plan_id: PLAN-1350
status: drafting
plan_revision: 1
feature_name: checked-vue-web-function-bindings
author: [codex]
created_at: 2026-12-13
updated_at: 2026-12-13
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang, auto-ui, auto-reader]
current_step: 0
total_steps: 5
---

# [PLAN-1350] 受检 Vue 组件调用本地 Web 函数

## 0. 变更摘要

为 [AutoUI PLAN-216](../../../auto-ui/docs/plans/216-reader-ace-vue-routes-and-document-surface.md) T-02 提供受检组件调用本地 Web 函数的最小接口。以 [READER-012](../../../auto-reader/docs/plans/012-pdf-product-reading-and-page-locators.md) 的文件选择与文档表面为消费样例。草案待确认，未改 AutoLang 源码。

## 1. 目标

组件事件可取得本地函数的真实返回值，允许同步字符串、布尔及异步字符串。代入错误参数、漏等 Future、缺实现与不支持目标均给出具名诊断。保留桌面目标选择与原生外部声明拒绝规则。

## 2. 架构方案

只在 AutoLang 实施。AutoUI 负责解析应用范围内的 use.web、选择 .web.at、检查转发导出、生成 ES import 和资源清单、页面卸载及运行期回传。AutoLang 检查绑定、参数、结果与等待关系，向受检 JS 组件发射端传递调用和可挂起事实。Reader 负责业务与服务会话。优先复用现有组件宿主能力，若 T-00 证实已有完整接口，直接交付可运行对照，回规划取消重复实现。

## 3. 技术栈

Windows、Rust dev/test、AGE 包受检投影、A2X SemanticView、A2TS widget fragment、Node。依赖取组内固定版本。仅添加带类型的本地函数调用，不开放通用脚本、动态执行、任意网络模块、原生 FFI 或新组件语法。

## 4. 需求分析与背景调查

依据[总览](../specs/overview.md)、[A2X 架构](../specs/auto-a2x/architecture.md)、[UI §15](../specs/ace-migration/m2-autoui.md)、[Design 51](../design/51-shared-a2x-and-hir-to-rust.md)和[现役路线](../design/strategy/ace-m2-delivery-roadmap.md)。核过 1072 与 1336 的职责。1336 的 web-port-probe 针对 AV 服务，未发现覆盖此调用的当前计划。

复现使用 AutoLang aced76190406ae5f4eaa9315837efdbaf908065f、AutoUI 7922a19a、Reader d3f9d57。AutoUI 的 ace_route.rs::resolve_page 进入 project_age_package_unit。crates/core/src/source/cst/project.rs 在 use.rs/use.c 投影处拒绝 use.web。crates/a2x-ts/src/fragment.rs 的 validate_view_admission 拒绝 native foreign 声明。crates/a2x-core/src/semantic_view.rs 的 age_http_suspends 和 crates/a2x-ts/src/lower/mod.rs 的 yield* 按 HTTP 挂起信息工作。仅复制 TS 不能建立受检调用和等待关系。

真实输入为 src/front/pages/reading_page.at 的 `mountProductEngine(pdfsid, .route_id, pdfhash).wait`，经 ports/engine_host.web.at 转到 engine_host.ts 的三个字符串参数、Promise<string> 返回。书架与详情还用零参 pickLocalFiles、pickCoverFile 和双参 transferLocalFile。picker_mode.web.at 为纯 Auto 同步实现。未知函数、同步派发与异步返回需分开验。

## 5. 详细设计

1. T-00 冻结最小本地绑定描述。至少保留模块与导出身份、参数次序与类型、结果、是否异步、调用源位置及内容身份。对同名不同路径、缺失、重复、不可解析签名予以区分。源文件解析和资源选择留在 AutoUI。缺少上游声明时不得伪造返回函数，仅有绑定且处于允许的组件目标才可调用。
2. 先核包检查入口 crates/core/src/source/packages.rs、source/age_package.rs 与现有组件宿主路径。同步本地 Auto 函数按既有检查。Web 函数通过已检查的局部符号映射至明确 ES 绑定。只允许已确认的值形态和一次等待，拒绝实参个数、类型、未等待及不允许挂起的位置。保持普通 Auto 模块及其它目标原语义。
3. A2TS 在 emit_widget_function_body_fragment 中消费受检事实，区分原 HTTP 请求与 Web 调用。跨 helper 传播挂起，保留 UTF-8、错误和单次求值。明确 Promise 拒绝、取消及旧实例迟到回包的宿主协议。不得假装 HTTP、改生成 JS、删 .wait 或切换旧编译器。输入变更使依赖缓存失效。
4. 给 AutoUI 可复现的签名和目标绑定样例、正反例及精确提交。216 对真实路由复验。无额外路线变更。

### 规范增量

| delta_id | 类型 | target | before/after | 理由 | AC |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/ace-migration/m2-autoui.md | 既有组件宿主与 HTTP 挂起 → 明确受检 Web 函数签名、目标隔离、挂起和错误协议 | 支持 Vue 本地端口并保留原有拒绝 | AC-01～03 |

## 6. 测试设计

均待执行。沿 crates/a2x-ts/tests/ts_ui_fragment.rs、ts_widget_host.rs、ts_named_rejections.rs 及包投影对应测试。先用 `cargo t --list` 核当前组，`cargo t ace-source --select-only`、`cargo t ace-a2x --select-only` 核归属。定向准备 `cargo test --offline --locked -p ace-a2x-ts --test ts_ui_fragment --test ts_widget_host --test ts_named_rejections --no-run`，再去掉 --no-run 定向跑。确认整机空闲后运行受影响的 `cargo t ace-source` 与 `cargo t ace-a2x`。记录 source、工具、依赖、准备、执行、清理、等待，各新增用例含子进程与清理不超过 10 秒。缺项、跳过、超时均未通过。

| ID | 区分性验证 |
|---|---|
| W1 | 真实包检查，纯 Auto 同步正例、本地导出正例、错类型、少参、重名、缺导出、漏等、非 Web 目标和 native foreign 反例，核诊断和源位置。变更签名后清洁与增量一致。 |
| W2 | Node 执行受检组件产物，0/2/3 个字符串参数，非 ASCII 动态输入，跨 helper 等待，按调用日志核顺序、次数、返回和异常。交错两个实例，销毁后旧回包不改变新实例。原有 HTTP GET/POST 与宿主调用保持通过。 |
| W3 | AutoUI 216 的最小路由样例实际接入，改真实导出值并重建后点击看到对应变化，撤去绑定拒绝并还原成功。真实四路由、浏览器打包和产品验收仍归 216 和 012。 |

## 7. 验收标准

- AC-01 work · W1 类型、来源、缓存和目标边界成立。
- AC-02 work · W2 同步、异步、错误、回收、旧操作均有运行结果。
- AC-03 work · W3 与 SD-01 一致，交付可复建样本和组结果。
- AC-04 review · 在冻结提交独立复演 W1～3 高风险腿，核零占位和既有拒绝。
- AC-05 merge · 精确交付、规范、归档、导航、临时目录对账，向 216 交接。

## 8. 执行步骤

拟使用 C:/Users/zhaop/.codex/worktrees/lang-1350/auto-lang，codex/plan-1350-dev。主检出只做计划簿记。独立输出 D:/autostack/plan-artifacts/plan-1350/。与其他编译器工作按符号和文件复核。若有任务跟踪器登记以下任务。

- [ ] T-00 work，确认后开始。复查 §4 的生产者和消费者，用 W1～3 最小样例确认是否已有可用接口，冻结签名、证据和责任，AC-01～03。
- [ ] T-01 work，依赖 T-00。实现必要的包绑定与受检视图事实，跑 W1，AC-01。
- [ ] T-02 work，依赖 T-01。实现组件片段与调用挂起，核 Node 和 AutoUI 消费，复验 W1～3 和受影响组，沉淀 SD-01，AC-01～03。
- [ ] T-03 review，依赖 T-02。冻结工作树并独立复演，AC-04。
- [ ] T-04 merge，依赖 T-03 通过。交付、归档并回传 216，AC-05。

## 9. 复审记录

2026-12-13 · stage: new · PLAN-1350 r1 · outcome: pass · next: 按 AGENTS.md §1 L1 确认后进入 work。取号前 master 2e0eea9df1。调查仅取 AutoUI PLAN-216 的材料。隔离工程 `auto-ui-tool gen-vue` 普通同源函数 0.4112 s 成功。`use.web greet from "src/front/greet.ts"` 加 `greet(.value).wait` 0.3901 s 生成 source.use-rs.syntax 诊断页。去掉导入 0.4025 s 报 unknown function。错误地把普通返回声明为 Future 而仍返回字符串，0.4177 s 报 expected future, found Str。仅为负控。原始资料 D:/autostack/plan-artifacts/plan-216/port/，无 AutoLang 实施或验收结论。

## 10. 待澄清事项

本计划只处理 AutoUI 要求的局部受检接口。若 T-00 发现必须新增跨目标公共协议或更改语言语法，由 AutoLang 回设计阶段裁定。现阶段不改变其他后端及原生外部声明政策。
