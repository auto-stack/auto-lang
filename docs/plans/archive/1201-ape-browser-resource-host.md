---
plan_id: PLAN-1201
status: archived
feature_name: APE 浏览器资源宿主与 Auto／ABC 验证
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 6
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

用户于 2026-12-03 通过 `/goal` 授权按 `docs/design/70-auto-plugin-engine.md` 与 `docs/design/strategy/ape-delivery-roadmap.md` 逐个计划推进 APE 路线。本次执行基面为工作树组 `D:/autostack/.wt/lang-1201/`（可写分支 `plan-1201-dev`：`auto-lang` `d9f51cce4b8a3e96b39c46f9cabb741646f8c562`、`auto-ui` `cea2f727b1c228cacc589194ad2cf839d7f68414`；只读兄弟 detached：`auto-down` `680255b3840c10f310b20eb2bbeff07cf864a13f`、`auto-web` `5d974063ba0d44c6052de0432c211595867f9d45`、`auto-man` `574c3bf844cf85c0bb33bde45655ead77797933b`、`auto-edit` `8a50610c13ca8f75b48c72ddfafad3aac394eae0`），唯一暂存区 `D:/autostack/plan-artifacts/plan-1201/` 已登记。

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

### 验证记录

1. `auto-ui-tools` 单测：`cargo test --manifest-path D:/autostack/.wt/lang-1201/auto-ui/Cargo.toml -p auto-ui-tools --lib editor_bridge` → `2 passed; 0 failed`（0.02s，含 `plan1201_editor_bridge_emits_ape_browser_resource_host`）；`plan677_code_editor_template_registers_bridge` → `1 passed; 0 failed`（0.01s）。
2. `auto-ui-runtime` APE 单测：`cargo test --manifest-path D:/autostack/.wt/lang-1201/auto-ui/Cargo.toml -p auto-ui-runtime --features ape-av --lib ui::code_editor::core::ape::tests` → `5 passed; 0 failed`（0.28s）。
3. 浏览器工程生成与构建：
   - 现状观测：`041-auto-edit` 主仓工程因上游既有 `dock_layout::layout_model` 含 `fn`（`source.unsupported: module dock_layout::layout_model: 'fn' is not part of this source profile`），`auto.exe build --render vue` 与 `p120_a2vue_prepare` 均在既有前置阶段退出（非本计划改动，已记录）。
   - 受检 Vue `code_editor` 验证应用（`plan-artifacts/plan-1201/ape-web-app`）经 `auto-ui-tool.exe --features "ace-vue ape-av"` 生成并通过 `vite build`（730 modules，2.68s–6.25s，产出 `dist/index.html`、`dist/assets/index.js` 885.10 kB）。
4. Playwright 真实 Chromium 探针（`examples/ui/041-auto-edit/tests/ape_browser_host.py`，提交 `auto-ui@35715032`）→ `ape_browser_host ok in 3.771s | prepareCount=3 rejectedUpdates=5 payloadRequests=5`，0 `pageerror`：
   - **V-01（AC-01）**：空页与 `.txt` 目标 0 次 `/ape/payload/*` 请求；两个 `.toml` 编辑器并发加载仅触发 1 次载荷请求且 `prepareCount=1`；金样 `"😀 e\u0301 é = true\r\nfalse = 1\r\n"` 验证 UTF-8 `[14,18]`/`[20,25]` → UTF-16 `[10,14]`/`[16,21]` → CM6 `[10,14]`/`[15,20]` 换算、`.ape-tok-constant` 渲染与 `#d19a66` 计算色、前插文本后区间同步平移无漂移。
   - **V-02（AC-02）**：450ms 延迟 `v1b` 在 `v2`（`.ape-tok-keyword`）提交后抵达被代次守卫丢弃（未覆盖 `v2`）；坏摘要（`ape.integrity`）、坏 JSON（`ape.resource`）及跨域载荷（`ape.origin`，即使同摘要已缓存）均拒绝并保留 `v2`（`rejectedUpdates=5`）；回滚 `v1` 命中浏览器摘要缓存且 `code_editor_undo` 撤销生效；卸载清空装饰保留正文。
   - **V-03（AC-03 / T-04 `source` 与 `abc` 独立实证）**：由 `auto-ape.exe compile`/`pack` 实产 `source` 与 `abc` 包分别投递：
     - **`source` 载荷**：浏览器宿主显式返回 `ape.compatibility` 拒绝（`sourceCompileCount=0`, `browserCallCount=0`，现有 `v1` 装饰不受影响）。缺口：① 浏览器侧无 ACE `source` 编译器（`ace-a2x-ts` 仅将服务端已校验的 `SemanticView` 降级为 ESM，不含前端编译）；② PLAN-1199 已明确禁止第三方 `source` 载荷。
     - **`abc` 载荷**：浏览器宿主显式返回 `ape.compatibility` 拒绝（`sourceCompileCount=0`, `browserCallCount=0`，现有 `v1` 装饰不受影响）。缺口：① `cargo check -p ace-av-core --lib --target wasm32-unknown-unknown` 虽 exit 0，但 `compact_abc.rs`/`abc_verify.rs`/`mir_verify/mod.rs`/`av.rs` 无条件调用 `std::time::Instant::now()`（`wasm32-unknown-unknown` 运行期 panic）；② 尚无 `wasm32` cdylib/Web Worker 执行宿主桥；③ `ring` Ed25519 验签不面向 `wasm32-unknown-unknown`。
5. 冻结固定组门禁：`cargo t auto-ape ace-ape` → `PASS: auto-ape`（7 executed, 0 excluded）、`PASS: ace-ape`（14 executed, 0 excluded），0 failures。

## 8. 执行步骤

实施前在支持原生 TODO 的环境登记以下 ID。实施、验证和复审使用同一组工作树。拟使用 `D:/autostack/.wt/lang-1201/{auto-lang,auto-ui}` 和分支 `plan-1201-dev`。唯一暂存区为 `D:/autostack/plan-artifacts/plan-1201/`，开工登记。

首期 A、B 均已交付。T-01 可并行启动，选择现有 CodeMirror 产品化入口、复用 PLAN-1183 TOML 包和统一 Unicode 金样。未交付的浏览器代码路径单独验证。

- [x] T-01 冻结浏览器产品入口与字节金样
  - owner_stage `work`。AC-01、AC-02。确认实际 CodeMirror 生命周期、来源隔离、离线受支持条件与资源上限。
  - [✅ 已完成] 冻结合同：① 浏览器产品消费入口为 `041-auto-edit` A2Vue 生成工程的 `CodeEditor`（`editorBridge.ts` + `checked_widget_view.js`）；② 默认关闭网络请求，仅在配置 `globalThis.__AUTO_UI_APE` 或 `ape.configure(...)` 后按同源约束（`location.origin` 且拒绝 `..`/`\`/`:`）按需拉取目录与资源载荷；③ 沿用 `editor.syntax/v1` 资源上限（规则 ≤ 8 KiB / ≤ 64 项、文档 ≤ 128 KiB、token ≤ 4096、SHA-256 `crypto.subtle.digest` 完整性校验）；④ 双坐标合同：资源计算输出 UTF-8 半开区间 `[start, end, category]`，经线性 UTF-8→UTF-16/CM6（1 单位换行）换算映射为 CodeMirror `DecorationSet`（`StateEffect`/`StateField`），编辑/选区/撤销连续保留；⑤ `source`/`abc` 载荷缺乏浏览器端编译器/AV 执行器时具名 `ape.compatibility` 拒绝并保留现有活动资源。

- [x] T-02 接入未选零读和版本映射
  - owner_stage `work`。依赖 T-01，AC-01、AC-02，实现资源路径、偏移和迟到结果判定。
  - [✅ 已完成] 在 `auto-ui` `crates/auto-ui-tools/src/vue.rs`（`generate_editor_bridge`、`generate_code_editor_component`）与 `crates/auto-ui-runtime/src/ui/ace_package_sfc/checked_widget_view.js` 落地浏览器 APE 资源宿主（`auto-ui@e76ff439`, `auto-ui@35715032`）：同源校验（先于缓存命中）、按需加载去重、SHA-256 校验、UTF-8→UTF-16/CM6 双坐标映射、`StateEffect`/`StateField` 代次装饰及 `apeRefreshCatalog` 过期代次丢弃。

- [x] T-03 在真实浏览器验收资源
  - owner_stage `work`。依赖 T-02，AC-01、AC-02，运行 Playwright 网络及实际绘制探针。
  - [✅ 已完成] 新增 `examples/ui/041-auto-edit/tests/ape_browser_host.py`（`auto-ui@35715032`），在真实 Chromium 验证 V-01 与 V-02 全项通过（3.771s，0 `pageerror`）。

- [x] T-04 分别探测源码与 ABC 执行
  - owner_stage `work`。依赖 T-03 和首期 B，AC-03。核已有浏览器 backend。可用路径执行同一金样及负控，其余登记必要后续。
  - [✅ 已完成] 使用 `auto-ape.exe` 打包真实 `source` 与 `abc` 分发件并在 Playwright 独立探测，两者均具名 `ape.compatibility` 拒绝且 `sourceCompileCount=0`、`browserCallCount=0`；已分别登记 `source` 与 `abc`（含 `ace-av-core` `wasm32-unknown-unknown` 实测）的精确缺口与前置条件。

- [x] T-05 独立复审
  - owner_stage `review`。依赖前述实施任务。AC-04，绑定提交、消费身份及规范增量。
  - [✅ 已完成] 独立复核 `auto-ui@e76ff439` 与 `auto-ui@35715032`：同源校验先于缓存命中、`apeRefreshCatalog` 代次守卫防延迟覆盖、UTF-8→UTF-16/CM6 双坐标换算、V-01/V-02/V-03 真浏览器探针（3.771s, 0 `pageerror`）及 `source`/`abc` 独立阻塞实证全部核实，无临时 workaround；`SD-01`（`ape-host.md`）与 `SD-02`（`ace-package-widgets.md`）已沉淀。

- [x] T-06 合入归档与清理
  - owner_stage `merge`。依赖独立复审。AC-05，冻结验证，依赖顺序快进合入，沉淀规范并归档，按 guard 清理。
  - [✅ 已完成] `cargo t auto-ape ace-ape` 全通过（`auto-ape`: 7/7, `ace-ape`: 14/14）；`plan-1201-dev` 已 `--ff-only` 合入 `auto-lang` `master` (`9abf80c66b`) 与 `auto-ui` `master` (`ac68d114`)；6 个工作树均经 `wt-guard.ps1` 验证 `clean` 后移除，`plan-1201-dev` 分支、工作树组 `D:/autostack/.wt/lang-1201` 及暂存区 `D:/autostack/plan-artifacts/plan-1201/` 已清空，`.retention/policy.json` 已刷新。

## 9. 复审记录

stage: new · PLAN-1201 r1 · outcome: pass（草案交接） · next: work（T-01，确认实施后）。新增 T-01～T-06、AC-01～AC-05。验收和复审结果待执行。

stage: goal | plan_id: PLAN-1201 | plan_revision: r1 | round: 1 | from: drafting | to: work | status: executing | outcome: pass | worktree: D:/autostack/.wt/lang-1201/{auto-lang,auto-ui} | commit: d9f51cce4b8a3e96b39c46f9cabb741646f8c562 / cea2f727b1c228cacc589194ad2cf839d7f68414 | next: work (T-02)

stage: review | plan_id: PLAN-1201 | plan_revision: r1 | round: 2 | from: execution_done | to: reviewed | status: reviewed | outcome: pass | commits: auto-ui@e76ff439, auto-ui@35715032 | checks: auto-ui-tools(editor_bridge 2/2 0.02s, plan677 1/1 0.01s), auto-ui-runtime ape(5/5 0.28s), ape_browser_host.py(3.771s, prepareCount=3, rejectedUpdates=5, 0 pageerror), ace-av-core wasm32 check(exit 0) | specs: SD-01(ape-host.md), SD-02(ace-package-widgets.md) | next: merge (T-06)

stage: merge | plan_id: PLAN-1201 | plan_revision: r1 | round: 3 | from: reviewed | to: archived | status: archived | outcome: pass | landing: auto-lang@9abf80c66b, auto-ui@ac68d114 | gate: cargo t auto-ape ace-ape PASS (7+14 executed, 0 excluded, 0 failed) | cleanup: wt-guard clean x6, worktrees/branches/plan-artifacts removed | next: goal-complete-review

## 10. 待澄清事项

T-01 固定真实消费者和同源目录入口。T-04 要求分别归因可行性与授权状态，浏览器发布第三方代码另由信任合同约束。
