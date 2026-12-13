---
plan_id: PLAN-1350
status: archived
plan_revision: 1
feature_name: checked-vue-web-function-bindings
author: [codex]
created_at: 2026-12-13
updated_at: 2026-12-13
supersedes_spec_components: [docs/specs/ace-migration/m2-autoui.md §15 UI-W3-A2R 接收（PLAN-1074）中的组件宿主与 HTTP 挂起条目]
new_spec_components: [docs/specs/ace-migration/m2-autoui.md · 2026-12-13 PLAN-1350 · 受检 Vue 组件的本地 Web 函数调用]
touched_goals: []
affects: [auto-lang, auto-ui, auto-reader]
current_step: 5
total_steps: 5
---

# [PLAN-1350] 受检 Vue 组件调用本地 Web 函数

## 0. 变更摘要

为 [AutoUI PLAN-216](../../../../auto-ui/docs/plans/216-reader-ace-vue-routes-and-document-surface.md) T-02 提供受检组件调用本地 Web 函数的最小接口。以 [READER-012](../../../../auto-reader/docs/plans/012-pdf-product-reading-and-page-locators.md) 的文件选择与文档表面为消费样例。work 阶段已完成 AutoLang 侧实现（提交 29e64367f0、7c63e9989d，分支 `plan-1350-dev`）；W3 的 AutoUI 实际接入腿移交 216，见 §7。

## 1. 目标

组件事件可取得本地函数的真实返回值，允许同步字符串、布尔及异步字符串。代入错误参数、漏等 Future、缺实现与不支持目标均给出具名诊断。保留桌面目标选择与原生外部声明拒绝规则。

## 2. 架构方案

只在 AutoLang 实施。AutoUI 负责解析应用范围内的 use.web、选择 .web.at、检查转发导出、生成 ES import 和资源清单、页面卸载及运行期回传。AutoLang 检查绑定、参数、结果与等待关系，向受检 JS 组件发射端传递调用和可挂起事实。Reader 负责业务与服务会话。优先复用现有组件宿主能力，若 T-00 证实已有完整接口，直接交付可运行对照，回规划取消重复实现。

## 3. 技术栈

Windows、Rust dev/test、AGE 包受检投影、A2X SemanticView、A2TS widget fragment、Node。依赖取组内固定版本。仅添加带类型的本地函数调用，不开放通用脚本、动态执行、任意网络模块、原生 FFI 或新组件语法。

## 4. 需求分析与背景调查

依据[总览](../../specs/overview.md)、[A2X 架构](../../specs/auto-a2x/architecture.md)、[UI §15](../../specs/ace-migration/m2-autoui.md)、[Design 51](../../design/51-shared-a2x-and-hir-to-rust.md)和[现役路线](../../design/strategy/ace-m2-delivery-roadmap.md)。核过 1072 与 1336 的职责。1336 的 web-port-probe 针对 AV 服务，未发现覆盖此调用的当前计划。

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

## 7. 执行记录（2026-12-13 work）

**交付面**（`plan-1350-dev`：`29e64367f0` 实现，`7c63e9989d` 组件形修复 + 文法身份重冻结 + SD-01）：

- 语法：`use.web <fn>[, <fn>] from "<path>"`（仅 `age-package` 面，规则 `age-use-web-fn-item`/`age-use-web-fn-tail`）；组件形 `age-use-web-item` 保留在其前。
- 描述：`crates/core/src/source/web_imports.rs` 的 `AgeWebImports { bindings: Vec<AgeWebBinding> }`；`AgeWebBinding { module, path, name, resolution }`；`AgeWebResolution = Local { module } | Host(AgeWebHostFn) | Unresolved { reason }`；`AgeWebHostFn { export_module, export_name, params: Vec<(String, AgeWebType)>, result, asynchronous }`；`AgeWebType = Str | Bool | Int`。
- 入口：`compile_age_package_widget_runtime_web(inputs, entry, alias, capabilities, web)` 与 `compile_age_package_widget_runtime_lazy_web(…, mode, web)`；既有入口对 `use.web` 具名拒 `source.use-web.target`。
- 调用：HIR 内在符号 `auto.web.call.v1/<id>`（同步）/ `auto.web.await.v1/<id>`（异步，类型 `~T`，须 `.wait`，计入 `age_http_suspends`）。
- 发射与运行期：`crates/a2x-ts/src/lower/mod.rs` 发射 `a2x_web_call(symbol, args)`，异步为 `a2x_web_take((yield a2x_web_settle(a2x_web_call(...))))`；运行期在 `crates/a2x-ts/src/runtime/widget_scope.js`。
- 身份：绑定摘要进入 `input_hash`，结果带 `web_imports_digest` 与 `web_calls: Vec<AgeWebCallFact { symbol, module, local, path, host }>`。
- 规范：SD-01 写在 `docs/specs/ace-migration/m2-autoui.md` 末节“2026-12-13 PLAN-1350 · 受检 Vue 组件的本地 Web 函数调用”。

**W1**（`crates/core/tests/cases/plan1350_web_bindings.rs`，7 例，真实包入口）全部通过：同步与异步导出、纯 Auto 本地导出、少参/多参/错类型/具名实参、漏 `.wait`、同步导出误加 `.wait`、缺绑定/缺模块/缺导出/重复/冲突/不可解析签名、非 Web 目标、绑定进入身份、惰性/整体/HTTP 通道一致。

**W2**（`crates/a2x-ts/tests/ts_web_calls.rs`，4 例，Node v25.2.1 真实执行）全部通过：0/2/3 参形状与调用顺序、单次求值与拒绝转 `A2xTrap`、双实例交错与迟到回包不落到已销毁实例、未绑定导入 fail-closed。

**逐例耗时**（固定组并行负载下 nextest 实测）：W1 1.30–1.93 s（单跑整文件 0.11 s）；W2 0.67–1.68 s（单跑整文件 0.18 s）。均低于 10 s。

**固定组**（`python scripts/fixed-tests.py <组> --prepare-only --debug-tools`，再 `--run-prepared <manifest> --out …`，debug profile；提交 `7c63e9989d`）：

| 组 | 选择 / 执行 | 原条件排除 | 结果 | 准备 | 执行 |
|---|---|---|---|---|---|
| ace-source | 1371 / 1371 | 1（ignored） | 1371 通过 | 0.7 s | 40.2 s |
| ace-a2x | 684 / 684 | 15（ignored） | 684 通过 | 10.6 s | 197.3 s |
| ace-source-syntax-927 | 13 / 13 | 0 | 13 通过 | 4 s | 4.9 s |
| ace-av（额外下游，非计划指定） | 2505 选中 / 2062 有终态 | 1（ignored） | **未全绿**：2034 通过、28 失败、304 无终态 | 147 s | 1800 s（组截止被杀，exit 124） |

冷编译准备（首次）：ace-source 375 s，ace-a2x 71 s。清理并入执行墙钟，未单列。Linux/WSL 腿按 2026-11-14 裁定排除：未执行、不计 PASS，归专用 Linux 环境。`experimental/ace` 不引用 `grammars/auto-source.at`，不受影响，未跑。

**ace-av 的红与无终态（未在基线重放，环境归因为我的判断而非实测对照）**：28 例失败分两类——(a) 23 例 0.0–0.5 s 即败，报未预构建的 provider/夹具：`foreign.prepared`（`parity1093_c.descriptor.json` 缺失，c_provider_1125 8 例 + import_fixture_1148 5 例）、`prepared ace_std_sqlite.dll missing`（sqlite_1301 3 例）、Python 车道（py_lane_probe_1094 7 例）；`--debug-tools` 准备不含 av-providers 准备车道。(b) 5 例超墙钟预算 `Resource { kind: ExecutionWall }`：crypto_1229 16.6 s、crypto_x509_1245 两例各 64 s、kv_zip_1064 213 s、httpclient_1184 229 s，运行期间机器同时有其他构建负载。304 例无终态是因为整组在 1800 s 截止被杀（HTTP/网络类居多），其中含 `plan981_age_package_av` 两例。这两类都不经过 AGE 包文法或 JS 组件通道；为覆盖本计划的真实触面，从同一准备归档定向重放 AGE 包相关用例（`test(/age_package|plan981_age|module_packages_960|widget|age_faces/)`）：**132 / 132 通过**，2.1 s。整组 ace-av 的全绿因此**没有取得**，如实记为未闭合的下游组结果；是否需要在空闲机器上重跑由复审裁定。

**首次运行发现并修复的回归**：`29e64367f0` 把语法项列表里的组件形备选替换成了函数形，`use.web component …` 落入 `source.use-rs.syntax`（`plan116_web_component` 2 例红）。`7c63e9989d` 恢复组件形并置于函数形之前，3 例复绿。同批包面 grammar id 具名重冻结：`572ce679…` → `93ad28e8…`，改名回放身份 `07ee56a6…` → `812afaa3…`；其余冻结面不变（`p981_grammar_ids_match_the_recorded_frozen_values` 通过）。

**环境归因**：`ace-a2x` 第一次运行 684 例全过但组判 FAIL，原因是负载退出后残留 `vctip.exe`（MSVC 遥测；`descendants live after workload exit`，`cleanup_complete: true`）。原样重放通过。两份日志都保留到 merge。

**未做 / 移交**：

- **W3 的 AutoUI 实际接入腿未执行**。“最小路由样例实际接入、改真实导出值并重建后点击”要改 auto-ui 源码，那是 216 T-02 的工作（另一仓、另一计划），本计划没有改 AutoUI。已交付的是下面的可复建绑定样例与宿主驱动协议；真实四路由、浏览器打包与产品验收归 216 和 012。AC-03 的 W3 腿据此**未闭合**，由复审裁定是否接受移交。
- 观察（非本计划引入，未深究，未记债务）：`WidgetLazyMode::SingleHandler { target_message: "Load" }` 对 HTTP 对照页与 Web 页都给出 `verify.ownership-required` ×2；`"Move"` 则不发射任何 handler。像是该模式自带的命名约定问题。
- 基面 master 本身不是 rustfmt 干净状态，只对三个新文件做了格式化。

**给 AutoUI PLAN-216 T-02 的绑定样例**（对应 Reader 的 reading_page.at）：

```rust
use ace_core::source::web_imports::{
    AgeWebBinding, AgeWebImports, AgeWebResolution, AgeWebHostFn, AgeWebType,
};

let export = |name: &str, params: &[AgeWebType], result, asynchronous| {
    AgeWebResolution::Host(AgeWebHostFn {
        export_module: "src/front/ports/engine_host.ts".into(), // 宿主自定的 ES 模块标识
        export_name: name.into(),
        params: params.iter().enumerate().map(|(i, ty)| (format!("p{i}"), ty)).collect(),
        result,
        asynchronous,
    })
};
let web = AgeWebImports {
    bindings: vec![
        AgeWebBinding {
            module: "app::reading_page".into(),
            path: "src/front/ports/engine_host.web.at".into(), // 与 .at 里所写路径逐字一致
            name: "mountProductEngine".into(),
            resolution: export("mountProductEngine", &[AgeWebType::Str; 3], AgeWebType::Str, true),
        },
        AgeWebBinding {
            module: "app::reading_page".into(),
            path: "src/front/ports/picker_mode.web.at".into(),
            name: "usesNativeFileDialog".into(),
            // 包闭包内的纯 Auto 同步模块，按普通模块导入检查
            resolution: AgeWebResolution::Local { module: "picker_mode".into() },
        },
    ],
};
let compiled = compile_age_package_widget_runtime_lazy_web(&units, "app::reading_page", alias, &caps, &mode, &web)?;
// compiled.web_calls：每个实际被调用的导出一条 { symbol, module, local, path, host }，
// 据此生成 ES import，并在页面装载时登记
// globalThis.__a2xWebImports[symbol] = <host.export_name 对应的函数>
```

宿主驱动：同步调用由运行期直接取返回值。异步调用时生成器交出一个 Promise，驱动 `await` 它后 `gen.next({ ok: true, value })` 或 `gen.next({ ok: false, error })`；拒绝由运行期转 `A2xTrap('Internal', 'web call rejected: …')`。页面卸载后销毁实例，不再恢复其生成器。`__a2xWebImports` 的登记与清理归页面宿主。完整可运行对照见 `crates/a2x-ts/tests/ts_web_calls.rs`（含参考驱动 `drive`）。

## 7. 验收标准

- AC-01 work · W1 类型、来源、缓存和目标边界成立。
- AC-02 work · W2 同步、异步、错误、回收、旧操作均有运行结果。
- AC-03 work · W3 与 SD-01 一致，交付可复建样本和组结果。（SD-01 与可复建样本已交付；W3 的 AutoUI 实际接入腿**未在本计划执行**，按用户 2026-12-13 裁定移交 AutoUI PLAN-216 T-02，债务 D-1350-01）
- AC-04 review · 在冻结提交独立复演 W1～3 高风险腿，核零占位和既有拒绝。
- AC-05 merge · 精确交付、规范、归档、导航、临时目录对账，向 216 交接。

## 8. 执行步骤

实际使用 D:/autostack/.wt/lang-1350/auto-lang（组含 auto-down 兄弟），分支 plan-1350-dev，基面 master 5abaa8363d。主检出只做计划簿记。独立输出 D:/autostack/plan-artifacts/plan-1350/。与其他编译器工作按符号和文件复核。若有任务跟踪器登记以下任务。

- [x] T-00 work，确认后开始。复查 §4 的生产者和消费者，用 W1～3 最小样例确认是否已有可用接口，冻结签名、证据和责任，AC-01～03。
- [x] T-01 work，依赖 T-00。实现必要的包绑定与受检视图事实，跑 W1，AC-01。
- [x] T-02 work，依赖 T-01。实现组件片段与调用挂起，核 Node 和 AutoUI 消费，复验 W1～3 和受影响组，沉淀 SD-01，AC-01～03。（AutoLang 侧完成；W3 的 AutoUI 接入腿按用户 2026-12-13 裁定移交 216，记 D-1350-01）
- [x] T-03 review，依赖 T-02。冻结工作树并独立复演，AC-04。（复审已做并有界修复；T-02 的 W3 腿仍未闭合）
- [x] T-04 merge，依赖 T-03 通过。交付、归档并回传 216，AC-05。

## 9. 复审记录

2026-12-13 · stage: work · PLAN-1350 r1 · outcome: execution_done · next: T-03 独立复审。worktree `D:/autostack/.wt/lang-1350/auto-lang` @ `plan-1350-dev`，基面 `5abaa8363d`，冻结提交 `7c63e9989d`（实现 `29e64367f0`）。调查参照 AutoUI `9c03d818`/`7922a19a`、Reader `d3f9d57`（只读）。W1 7/7、W2 4/4；固定组见 §7。材料目录 `D:/autostack/plan-artifacts/plan-1350/`（仅日志；临时探针工程已删，未散落到其他目录）。T-02 的 AutoLang 侧完成，W3 移交 216。

2026-12-13 · stage: new · PLAN-1350 r1 · outcome: pass · next: 按 AGENTS.md §1 L1 确认后进入 work。取号前 master 2e0eea9df1。调查仅取 AutoUI PLAN-216 的材料。隔离工程 `auto-ui-tool gen-vue` 普通同源函数 0.4112 s 成功。`use.web greet from "src/front/greet.ts"` 加 `greet(.value).wait` 0.3901 s 生成 source.use-rs.syntax 诊断页。去掉导入 0.4025 s 报 unknown function。错误地把普通返回声明为 Future 而仍返回字符串，0.4177 s 报 expected future, found Str。仅为负控。原始资料 D:/autostack/plan-artifacts/plan-216/port/，无 AutoLang 实施或验收结论。

2026-12-13 · stage: review · PLAN-1350 r1 · outcome: pass-with-findings → 有界修复后待用户裁定 · 独立复审（只读子代理，非实现者）在 `7c63e9989d` 上复演：W1 7/7（0.10 s）、W2 4/4（0.19 s，Node v25.2.1）、`plan116_web_component` 3/3、文法冻结 5/5、`ts_widget_host`/`ts_ui_fragment`/`ts_named_rejections` 6+7+3；自建负控 C0/C1/C2 通过，**C3 抓到泄漏**（闭包内 panic 被捕获后，同线程下一次无宿主编译返回 Ok）。健康面干净：生产代码无调试输出、无 TODO/HACK，三个新文件 rustfmt 通过，ace-core 26 条警告全在改动之外。

**发现与处置**：

| # | 级别 | 发现 | 处置 |
|---|---|---|---|
| 1 | major | `with_web_imports` 无 Drop 守卫，panic 后宿主作用域残留 | 已修：Drop 守卫恢复（`1cdfe0b9b4`）；W1 新增 panic 负控断言（捕获 panic 后无宿主编译仍拒 `source.use-web.target`） |
| 2 | minor | 规范称 A2R 由“视图准入”拒绝并引用了不存在的消息 | 已改规范：降级器拒绝（`call target def #N is not an admitted function`），并写明**无测试**、只有代码路径保证 |
| 3 | minor | 规范/文档称 `web_calls` 只列“实际调用”的导出，实际列全部宿主绑定 | 已改规范与入口文档注释（`bbe8c6994b`）为“每个宿主绑定的导出各一条，不论是否调用”；未改行为 |
| 4 | minor | 具名实参拒绝无测试 | 已补：`pdfsid: a` → `source.use-web.argument`，恰一条 |
| 5 | minor | “改签名即改输入”断言空转（改后编译失败，哈希被丢弃） | 已改为重命名形参（仍可编译）并 `assert_ne` |
| 7 | note | “挂起函数不得作回调”这条拒绝全仓无测试（HTTP 与 Web 皆无） | 未补，留给合并时记债务 |
| 8 | note | `source.use-web.syntax`（坏路径）与同名冲突两条拒绝只有代码阅读；`signature()` 每次克隆整张 hosts 表 | 未补 |
| 11 | note | `SingleHandler("Load")` 对 HTTP 对照页与 Web 页都给 `verify.ownership-required`，即“惰性通道一致”不等于“惰性通道可用”；AGENTS §3 要求记入 KNOWN-DEBT | 未记：master 上 `KNOWN-DEBT-AND-RISKS.md` 有他人未提交改动，合并时再记 |
| 12 | note | ace-av 28 例失败的逐例清单无法从保留日志追溯 | 已把完整 `run.stderr` 存入材料目录（`logs/ace-av.run.stderr.txt`，292 KB） |
| 13 | note | frontmatter 的 `supersedes_spec_components` 引用的节标题不存在 | 合并时改为实际标题 |
| 6 | — | AC-03 的 W3 腿未执行 | 见下，未处置 |
| — | — | ace-av 整组未全绿，且无基线对照 | 复审意见：合并前应在空闲机器上跑一次带 provider 准备车道的完整 `ace-av`；**未执行** |

**修复后的冻结提交**：`bbe8c6994b`（`1cdfe0b9b4` 代码与规范修复 + `bbe8c6994b` 仅一行文档注释）。固定组在 `1cdfe0b9b4` 上重跑：ace-source 1371/1371（准备 3.8 s，执行 23.9 s）、ace-a2x 684/684（准备 37.3 s，执行 267.1 s），均 PASS；W1 逐例 0.09–0.17 s，W2 逐例 0.27–0.29 s（本次机器空闲，远低于首轮的 1.3–1.9 s）。`bbe8c6994b` 只改注释，未重跑组。

**仍未闭合（交用户裁定）**：AC-03 的 W3 腿（AutoUI 实际接入）未执行，移交 216；ace-av 整组未取得全绿。



2026-12-13 · stage: merge · PLAN-1350 r1 · outcome: merged → archived · 用户裁定（2026-12-13）：**先合并，W3 由用户到 AutoUI 会话做 PLAN-216**。

- **合并提交**：auto-lang master `2e68cc08cd`（`feat(ace): check host-bound Web function imports in AGE packages (Plan 1350)`），父提交 `47dd497495` + `plan-1350-dev@bbe8c6994b`；合并后受影响文件与分支逐字一致。master 工作区有他人未提交改动，未经 stash：以 `git merge-tree --write-tree` 求树、`commit-tree` 生成合并提交、再只检出分支改动的 18 个路径（与在途改动零重叠）。**未 push**。
- **合并后 master 复验**（`2e68cc08cd`，203 s 含编译）：W1 7/7、W2 4/4、`plan116_web_component` 3/3、文法冻结 5/5、`ts_widget_host`/`ts_ui_fragment`/`ts_named_rejections` 6+7+3，全部通过。
- **ace-av 整组（标准工具准备车道，空闲起步，`bbe8c6994b`）**：准备 998 s，执行 1816 s，**FAIL**——2505 选中 / 2346 有终态：2315 通过、31 失败、362 无终态（1800 s 组截止，exit 124）。31 红 = 23 例准备类（`foreign.prepared`/`parity1093_c closure missing` 13 例、SQLite provider dll 3 例、Python 车道 7 例；测试到 worktree 的 `target/debug` 找 provider 产物，该车道在本 worktree 未生成）+ 8 例墙钟/时限超预算（进程派生、线程、IO 管道类，11–125 s）。AGE 包家族：`plan981_age_package_av` 69/71 通过、2 例无终态，`age_package` 72/109 通过、37 例无终态；此前定向重放 132/132 已覆盖。归因来自错误消息，**未做基线对照**；整组未取得全绿，记 **D-1350-04**。
- **债务**：D-1350-01（W3 移交 216）、D-1350-02（`SingleHandler("Load")` 的 `verify.ownership-required`）、D-1350-03（三条无测试的拒绝）、D-1350-04（ace-av 未全绿），均登记 `docs/plans/KNOWN-DEBT-AND-RISKS.md`。
- **交接 AutoUI PLAN-216 T-02**：绑定样例与宿主驱动协议见 §7；入口 `compile_age_package_widget_runtime_lazy_web`；规范 `docs/specs/ace-migration/m2-autoui.md` 的“2026-12-13 PLAN-1350”节。216 完成真实路由接入后关闭 D-1350-01。

## 10. 待澄清事项

本计划只处理 AutoUI 要求的局部受检接口。若 T-00 发现必须新增跨目标公共协议或更改语言语法，由 AutoLang 回设计阶段裁定。现阶段不改变其他后端及原生外部声明政策。
