---
plan_id: PLAN-1273
status: executing              # drafting → executing → execution_done → reviewed → archived
feature_name: age-source-backend-wiring
author: []
created_at: 2026-12-07
updated_at: 2026-12-07

# /auto-plan:review 结束时填写：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [ace-migration/m2-autoui.md]   # 受影响的 specs 路径，如 [auto-lang/vm]
current_step: 1
total_steps: 6
---

# [PLAN-1273] AGE 组件面 `--source` 接入应用自带的后端（关闭 D-1254-01）

## 变更摘要

2026-12-07 用户裁定：D-1254-01 走「接入后端提供方」——让 `ace_node_desktop_window --source
…/015-notes/src/front/app.at` 真正装载，而不是把含后端调用的 handler 判为缺席。

跨两个仓：

- **auto-lang**（本仓，主责）：事件车道把「调用**已声明的同单元函数**」判为域外效果，
  含这类调用的 handler 被整段置为缺席。改为按名核对——被调名是本单元声明的 `fn` 项时不算域外；
  未声明的裸名照旧拒绝。运行时不需要新机制：被调函数体内的 `Http` 宿主调用已能在被调帧挂起并恢复
  （探针实测，见下）。
- **auto-ui**（组内兄弟 worktree）：`--source` 入口目前对导入 `back.api` 的源**跳过**后端合同内联，
  且挂的是不带后端的 `UiHttpProvider`。改为：按 `src/back/api.at` 生成组件面可用的合同、随源内联，
  并给组件引擎挂上带 `FileBackendSession` 的 provider（与 `--project` 的 merged 拓扑同一套
  `back_proxy::load_back_session` + `UiHttpProvider::set_backend`，进程内、零 TCP）。

## 目标

- G1：015 经 `--source` 装载：退出 0、`errors=[]`、`frames_rendered ≥ 1`，不另起后端进程。
- G2：含后端调用的 store handler 在事件车道上**在场**并可派发；每个后端调用在位挂起、结果回来后
  从原处继续，后续语句读到的是新数据。
- G3：不放宽 fail-closed——未声明的裸调用名、宿主通道调用仍是施工前的行为；provider 缺席时
  含 `Http` 的 handler 具名拒且状态回滚；入口导入 `back.api` 而 `src/back/api.at` 缺失时具名拒。
- G4：不导入 `back.api` 的简单源（104/105/012/013/022 等）行为不变。

## 需求分析与背景调查

### 已核实的事实（读代码 + 探针）

- **`--back-origin` 在 auto-ui 里并不存在**：只出现在一条注释里
  （`crates/auto-ui-runtime/src/ui/ace_node_desktop.rs:4076`）。示例自解析参数
  （`examples/ace_node_desktop_window.rs:51-87`），真实开关是环境变量
  `AUTO_UI_BACK_TOPOLOGY=split` + `AUTO_UI_CHECKED_BACK_SPLIT`。PLAN-1146 记录里的
  `--back-origin` 入口按当前代码无法复现（另记，不在本计划修）。
- **`--project` 的 merged 拓扑怎么接的后端**：`load_front_package`
  （`ace_node_desktop.rs:4035-4126`）调 `ace_back_api::append_contract`
  （`src/ui/ace_back_api.rs:314-418`）读 `src/back/api.at`，**生成一个 `back::api` 单元**，
  每个后端函数形如 `pub fn update_note(…) ~T { … json.parse(Http.put_json("auto:back:/api/…", payload)) … }`。
  auto-lang 对 `back.api` 一无所知，它只是 auto-ui 的约定。`auto:back:` 地址由
  `UiHttpProvider::http_start`（`src/ui/ace_state_bridge.rs:1560-1651`）在进程内转给
  `FileBackendSession.native_json`；没有后端时具名拒「checked backend session unavailable」。
  后端不是编译出来的 Rust：`back_proxy::load_back_session`（`src/back_proxy.rs:1869-1933`）
  把 `api.at`+`db.at` 交给 `auto_lang_core::vm::codegen` 解释执行。
- **`--source` 现状**：导入 `back.api` 的源跳过 prep（example `:235-251`），
  `load_source` → `load_component_source` → `ComponentEventSessionProgram::compile`。
  `inline_back_api_contract`（`ace_source_prep.rs:1827-1871`）只在 `P115_LEGACY_PREP` 下跑。
  provider 已挂（`ace_node_desktop.rs:3838-3842`），但是 `UiHttpProvider::new()`——**不带后端**。
- **拦住 015 的不是 PLAN-1254 那层**：探针（临时，已撤，留档 `plan-artifacts/plan-1273/spike.rs`）
  在当前 master `778a9f22c5` 上实测：

| 形态 | 编译 | 派发 |
| --- | --- | --- |
| A：`fn fetch_id() int` 体内调 `Http.get_json`，handler 赋值右值 `fetch_id()` | 过 | `SuspendedHttp`；provider 收到 `auto:back:/api/notes`；注入结果后恢复，`label == 5` |
| B：同上函数，语句位 `persist("a")`（丢弃返回值） | 过 | **`handler … uses a foreign host effect; the event lane leaves it absent`** |
| D：语句位 `persist("a").await`（普通函数上写 `.await`） | 过 | 同 B，缺席 |
| E：赋值右值 `list_ids().await`（普通函数） | 拒 | `source.age.await: .await needs a ~T (deferred) value` |
| C：`fn … ~T { … }`（合同原形） | 拒 | `type Future<..> is not part of this source profile` |

  结论：①运行时已支持在被调帧挂起/恢复；②真正拦住的是 `is_foreign_call_expr`
  （`age_component.rs:224-252`）——裸调用名不是登记的宿主裸调用就算域外，
  `has_foreign_handler_calls` 把整个 handler 置为缺席；③**组件面不支持返回 `~T` 的函数**，
  合同不能原样内联。

## 架构方案

**推荐（B 合同方言 + auto-lang 按名放行）**

- auto-lang：`is_foreign_call_expr` 的 `ExprKind::Call` 分支增加「被调名 ∈ 本单元声明的 `fn` 项」。
  分类处拿不到单元项表，需要把已声明函数名集合传下去（`has_foreign_handler_calls` 的调用链）。
  这同时覆盖语句位与右值位、覆盖 store handler 与 widget handler。
- auto-ui：`--source` 入口在 prep 阶段生成**组件面方言**的合同——函数体去掉 `~T` 与返回处的
  deferred 包装，直接返回载荷（`Http` 宿主调用自身会挂起，不需要 `.await` 承载）；调用点的
  `.await` 由 prep 剥掉（形态 E 表明右值位的 `.await` 在普通函数上会被拒）。
  随后把带后端的 provider 挂到组件引擎。

为什么不让 auto-lang 支持 `~T` 函数（合同两面同形）：那要动事件车道的类型面与 await 降级，
影响面远大于本计划；而 prep 本来就在逐源改写。留作后续统一项，不在本计划做。

**备选（把 `--source` 导到包面车道）**：零 auto-lang 改动，但等于 `--source X ≈ --project X`，
组件面失去独立意义，且包面要求工程根（`pac.at`/`src/back`），裸文件入口要另走回退。不推荐。

## 详细设计

### auto-lang

- `age_component.rs`：新增「本单元声明函数名」的来源（与 `derive_event_items` 编译 `fn` 项用的是
  同一份解析结果，不能各读各的）；`is_foreign_call_expr` 增参。
- `hook_stmts_lower` 语句位检查同步：裸调用名 ∈ 已声明函数时放行（否则 B/D 形态编译都过不了）。
- 遮蔽：handler 局部量/形参/循环变量与函数同名时，调用按原规则（局部量不是函数，保持原诊断），
  不因本次放行而改变。
- 不动：`is_bare_callee` 登记表、`is_http_host_call`、widget 宿主 provider、包面车道。

### auto-ui

- `ace_source_prep.rs`：`prepare_component_source` 对导入了 `back.api` 的源不再整体跳过，
  而是解析 `src/back/api.at`（`auto_lang_core::config::resolve_back_api`），按合同方言内联；
  `api.at` 缺失 → 具名拒 `source.age.back-api: missing back/api.at`（沿用包面的码与文案）。
- `ace_node_desktop.rs` `load_source`：入口（或其并入的 store 单元）导入 `back.api` 时，
  `back_proxy::load_back_session` 建后端会话并 `UiHttpProvider::set_backend`；不导入时保持
  `UiHttpProvider::new()`，不建后端、不读 `src/back`。
- 不改 `--project` 路径与生成的包面合同。

## 测试设计

auto-lang 永久测试 `experimental/ace/crates/av/tests/cases/plan1273_called_fn_http.rs`
（conformance 的 ace-av 组，无窗口），把探针 A–E 固化：

- 正例：语句位调用、右值位调用、丢弃返回值、同一 handler 里先后两次后端调用（第二次读到第一次的结果）。
- 恢复：注入结果后从挂起处继续，状态落账；跨会话不残留。
- 负例：provider 缺席 → 具名拒、状态回滚；未声明裸名 → 施工前的墙③诊断不变；
  宿主通道调用 → handler 缺席不变；局部量遮蔽函数名 → 不放行。

auto-ui：prep 单测（合同方言生成、`.await` 剥除、`api.at` 缺失具名拒）+ `load_source` 接线单测；
015 实机收据见验收。

## 验收标准

- AC-01：auto-lang 永久测试全绿；含已声明函数调用的 handler 在场可派发，`Http` 在被调帧挂起/恢复。
- AC-02：015 `--source` 收据：退出 0、`errors=[]`、`frames_rendered ≥ 1`、首屏有种子笔记；
  不带 `AUTO_UI_BACK_TOPOLOGY=split`、不另起后端进程。记录二进制 SHA256 与两仓提交。
- AC-03：负例——入口导入 `back.api` 而 `src/back/api.at` 缺失 → 非 0 退出、具名文案；
  provider 缺席 → 具名拒且零效果；未声明裸名、宿主通道调用行为与施工前一致。
- AC-04：不导入 `back.api` 的源收据不变（取 D-985-W1-03 表里 `--source` 可装载的 012/013/018/022
  施工前后对照，首错逐字相同或均为 exit 0）。
- AC-05：`cargo t ace-source` PASS；`cargo t ace-av` 按 PLAN-1146 口径记录；auto-ui 运行时
  prep/bridge 相关单测绿。
- AC-06：`m2-autoui.md` 更新；KNOWN-DEBT D-1254-01 关闭；`--back-origin` 入口不存在一事另记。

## 执行步骤

- [ ] **T-01｜work｜auto-lang 放行**：`age_component.rs` 的 `is_foreign_call_expr` 与语句位检查
  按「已声明函数名」放行。验证：把 `spike.rs` 的 B/D 形态变为在场。
- [ ] **T-02｜work｜auto-lang 永久测试**：`cases/plan1273_called_fn_http.rs` + 注册；删临时探针。
  验证：`cargo test --locked --offline -p ace-av --test conformance plan1273`。
- [ ] **T-03｜work｜auto-ui 合同方言**：组内加 auto-ui worktree（分支 `plan-1273-dev`）；
  `ace_source_prep.rs` 生成并内联组件面合同、剥调用点 `.await`；prep 单测。
- [ ] **T-04｜work｜auto-ui 接线**：`load_source` 建后端会话并 `set_backend`；接线单测。
- [ ] **T-05｜work｜收据与回归**：015 `--source` 正例 + AC-03/AC-04 负例与对照；
  `cargo t ace-source`、定向回归；auto-ui 单测。
- [ ] **T-06｜review+merge｜独立复审 → 规范沉淀 → 两仓各自合回 master → 清理**。

## 复审记录

## 待澄清事项

- 确认采用推荐方案（合同方言 + auto-lang 按名放行），而非让 auto-lang 支持 `~T` 函数。
- PLAN-1146 记录的 `--back-origin` 入口在当前 auto-ui 上不存在；本计划不复活它，仅在规范里更正。
  如需该开关，另开计划。
