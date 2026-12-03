---
plan_id: PLAN-1188
status: archived
feature_name: Coder 原多文件工程的共用 ACE A2R 前门
author: [Codex]
created_at: 2026-12-02
updated_at: 2026-12-04
plan_revision: 2
current_step: 9
total_steps: 9
depends_on: [PLAN-960, PLAN-978, PLAN-982, PLAN-1115, PLAN-1116, PLAN-1194, PLAN-1195]
supersedes_spec_components: [docs/specs/ace-migration/m2-modules.md, docs/specs/ace-migration/m2-man-gen.md]
new_spec_components: []
touched_goals: []
affects: [ace-source, ace-package-binding, ace-a2r, auto-man]
---

# [PLAN-1188] Coder 原多文件工程的共用 ACE A2R 前门

## 0. 变更摘要

2026-12-03 r2。P1＋P2 已阶段合入。新增 [PLAN-1194](1194-ace-a2r-package-stdlib-data-compat.md) 和 [PLAN-1195](1195-ace-a2r-controlled-host-streaming-network.md) 承接 P3 前置。T-07 只等各自的共用收据，监听专属收据只挂 T-06。保留原工程验收与最终复审。

2026-12-02 r1。根据用户对 984 的排程裁定，新建一个共用计划，先验证并扩展层级工程发现和包绑定，再沿两个原工程的实际缺口补源码前门、受检 lowering 与 Rust 发射。共用链路验收交 [PLAN-984](984-ace-m2-os-apps.md)；B-CODER、B-CODERS 继续在 984 各自完成产品验收。本次仅立项。

## 1. 目标

让 `auto-coder/coder` 与 `auto-code-rs/auto` 的原多文件 Auto 工程从公开 ACE A2R 入口一次编译，生成完整可构建的 Rust 工程，并从干净目录真实编译和运行。保留原模块目录、源码业务、公开签名、可见性和诊断原位。两个入口分别有工程收据、有效输出与原预期，记录实际 `engine=a2r` 和旧执行路径分派计数为零。

本计划交共用工程能力和两个原工程的构建、运行接收证据。双 provider、SSE、权限、工具、会话、取消与恢复等原完整产品义务仍由 984 的 B-CODER／B-CODERS 按各自合同验收。独立 Auto Edit、OS064、全语言能力清点以及无实际原工程用例的 profile 扩展各沿其责任线。

## 2. 架构方案

沿 982 的实现扩展，数据流为 原入口与工程配置 → AutoMan 受控根目录发现和显式模块输入 → AutoLang 包身份、依赖与公共项绑定 → 现有 `compile_package_product`／受检中间表示 → `RustTargetProvider` 生成文件集 → 仓外冷构建和真实运行。AutoMan 持有路径与工程归属，Core 消费带完整身份的模块输入。两个阶段复用现有包图、错误、资源预算和构建产物发布规则。

T-01 先核本包的多段模块路径与现有跨包导入如何消歧。现有 flat 工程、跨包私有项拒绝、缓存和模块稳定身份均纳入兼容验证。若方案涉及包身份、缓存格式或公开协议迁移，在 T-01 提出正式设计增量和迁移方案，按仓规先固化合同再改实现。

## 3. 技术栈

AutoLang ACE Rust workspace、`packages` 前门、`ace-source-query`、`ace-a2x-store`、`ace-a2x-rust`；AutoMan `auto rust` 与适用的正式工程目标入口。以原工程确证的 Windows 候选工具链和隔离运行环境作为首批验收基线，验证范围随原工程合同登记。

## 4. 需求分析与背景调查

- **授权**。用户通过 `/goal 完成计划1188` 授权全链端到端交付（`/auto-plan-goal`：建组树、work 实施与有界修复、独立 review、merge 规范沉淀、归档与清理，不改动目标/验收/预算/仓库范围）。含 AutoLang 语言与包前门和 AutoMan 公开工程入口的受检接线。两个产品仓提供原始样本与独立预期，产品业务改动归 984。
- **工作树与依赖基线（2026-12-02 建组）**：`D:/autostack/.wt/lang-1188/{auto-lang@4519c99ff5 (plan-1188-dev), auto-man@7c3fd82 (plan-1188-dev), auto-down@ab065c6 (detached), auto-ui@bead68c4 (detached), auto-web@5d97406 (detached)}`；暂存区 `D:/autostack/plan-artifacts/plan-1188/`（已登记至 `.retention/policy.json`）。
- **前置和复用**。[960 模块能力](archive/960-ace-m2-modules.md)、[978 SDK 与构建](archive/978-ace-m2-build.md)、[982 工程 A2R](archive/982-ace-m2-man-gen.md)、[1115 A2R 语言与库](archive/1115-ace-a2r-language-and-stdlib.md)、[1116 A2R 工程](archive/1116-ace-a2r-foreign-and-project-delivery.md)均已归档。以 [模块规范](../specs/ace-migration/m2-modules.md)、[AutoMan §4](../specs/ace-migration/m2-man-gen.md#4-rust-多模块与桌面-iced-a2r-cli982rust--v-ui-cli-iced) 与 [构建规范](../specs/ace-migration/m2-build.md)定已交范围。
- **当前实读**。AutoLang 主线 `4519c99ff5`；AutoMan `7c3fd82`。`auto-man/crates/auto/src/cmd_trans.rs::rust_via_a2r` 通过入口同目录 `read_dir` 和 `file_stem` 构造输入。`auto-man/crates/auto-man-runtime/src/target.rs` 也消费包级 Rust 渲染；T-01 按两项目的实际入口核实其工程模式和写盘语义。AutoLang `crates/auto-lang-ace-host/src/rust_transpile.rs::transpile_package_rust` 追加冻结 stdlib 输入，再经 `compile_package_product` 和 `RustTargetProvider`。模块规范当前要求单个模块 ID 为标识符，已记载部分 `pub type` 与 `pub use` 能力，反馈中的拒绝须回到具体语法形状、目标前门与阶段归因。
- **冻结原件**。Auto Coder `32dca46` 的 `auto-coder/coder/pac.at`、`coder/main.at`；Auto Code Rust `e9c5af6` 的 `auto-code-rs/auto/main.at`、根 `Cargo.toml` 与 `auto/rust/Cargo.toml`。两边 `main.at` 都实际使用 `use tools.registry: ToolRegistry`、`use runtime.agent: ...`。两边 `api/mod.at` 在当前检出均为空文件。T-01 区分仅登记模块的空 `mod.at`、纯重导出模块和有执行项的模块。
- **待复验基线**。984 反馈的候选探针报告 Auto Coder 0/64、Auto Code Rust 0/23，以及模块身份、词法、类型形状等首错。现存 `plan-artifacts/plan-984/coder-probe/src/main.rs` 已用于 Edit 探针。T-01 重新冻结两原工程实际可达闭包、入口、精确源码及 SHA、工具与 SDK 身份、命令、编译阶段和原始诊断；数字按复跑据实登记。Scheduler 对照仅用于定位不同 profile 的边界。
- **工作位置**。后续从主线建立 `D:/autostack/.wt/lang-1188/{auto-lang,auto-man}`，实际改动仓各一棵 `plan-1188-dev` 组树，所需兄弟依赖按仓规固定。原工程只读输入与构建副本、探针及仓外输出统一用 `D:/autostack/plan-artifacts/plan-1188/`。安装、构建与业务数据均用隔离目录。

## 5. 详细设计

| 阶段 | 任务与交付 | 前置与可并行项 |
|---|---|---|
| P1 工程发现与绑定 | T-01 冻结复现与身份合同；T-02 实现 AutoMan 发现和显式模块输入；T-03 让 AutoLang 绑定层级模块、跨目录 `use` 和实际 `mod.at` 形状。 | T-01 确认共享输入合同后，AutoMan T-02 与 AutoLang T-03 可并行。阶段门由公开入口运行嵌套小工程，同时保留原同目录工程。 |
| P2 原工程语言与 A2R 缺口 | T-04 按复跑诊断补反引号 FStr 非重叠语法／投影；T-05 处理已证实缺口中的公开声明、枚举、可变方法、文本与集合字段及各自的受检后端。 | T-04 可用 T-01 最小复现先行。T-05 的工程覆盖以 P1 实际闭包为准，可提前验证独立最小例；共同 grammar、HIR、绑定文件排定单写，合流后统一复验。 |
| P3 双消费者接收 | T-06 Auto Coder、T-07 Auto Code Rust 各自原产品入口生成、冷构建和运行；T-08 冻结独立复审；T-09 合入、规范与正式交接。 | T-07 可在 984 B-CODERS-I 的正式生产源和 1194/COMMON、1195/COMMON 齐备时复验。T-06 的准备可并行，正式复验取 T-07 结果、984 B-CODER-I 源集、共用收据和 1194/CODER-DATA、1195/CODER-LISTEN。最终 `depends_on` 汇总两案，具体启动和接收按此表。 |

阶段技术判据：

- **P1 身份**。T-01 记录模块路径和文件来源的唯一映射、目录入口与同名模块规则、包内与跨包优先级、已有 flat ID 的兼容方式。AutoMan 明确实际工程根和源闭包，“同名不同目录”可区分，坏路径、歧义、环或越出工程根具名拒绝。空声明单元与仅重导出单元各用正反例。路径／重导出变化须失效实际受影响的身份，重定位与遍历顺序不应改变等价输入的产物。
- **P2 语言**。T-01 建原源码到最小样本映射。先判定拒绝位于词法、投影、绑定、受检 lowering 或 provider 的哪一段，复用现有语义。FStr 核字面片段、插值求值与转义，格式或插值非法保原 span；`pub`／enum／可变方法及文本／列表字段按各自最小正反例实测可见性、类型、所有权和输出。原 scope 仍不能表示的合法构造具名交 owner，原工程出口保待验。
- **P3 发布**。公开工程命令必须选中真实 A2R producer，生成完整 Rust 闭包且可在仓外冷构建。错输入或生成失败保留上次可用文件集，可用修复后的同入口恢复。对可再现缓存与包形态，以实际读用的身份作为断言。两项目只用隔离配置、测试 provider 或可控本地协议服务，记录进程与资源终态。

### 规范增量

| delta_id | 动作 | 规范 | 交付时录入的规则 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-modules.md` | 实证支持的层级模块身份、目录入口、跨目录导入和重导出，附兼容、拒绝与缓存身份 | AC-01、AC-02 |
| SD-02 | modify | `docs/specs/ace-migration/m2-man-gen.md` | AutoMan 公开发现与候选构建路径、已交语言域、失败恢复、两个原工程的执行边界和接收身份 | AC-03 至 AC-07 |

## 6. 测试设计

下列验证待执行。语言改动按实际触面使用 `cargo t ace-source ace-syntax ace-lowering ace-host ace-a2x case-a2r-language-parity` 的适用固定组和相邻共享消费者。AutoMan 复用 `cargo test -p auto --features ace-candidate --test plan982_rust_multifile_cli` 与真实公开工程入口，T-02 固定新增工程回归；T-06／T-07 按实际候选二进制、项目形态和工具版本在计划内登记完整命令。每组保正例、错源／错绑定或身份对照、修复后重放和子进程终态。固定组及产品结果均绑定冻结提交。

| 用例 | 工程入口与独立预期 | 对应验收 |
|---|---|---|
| V-01 分层普查 | 两个原工程跑公开 CLI 发现，再用同一显式闭包跑包前门与 A2R 发射；分阶段输出源码 span、类型面与诊断。源、根、入口、哈希、可达表、旧构建/规范预期各自可追溯。 | AC-01 |
| V-02 包身份与导入 | 两层目录、同名叶模块、空 `mod.at`、只含重导出的 `mod.at`、同包及跨包混合小工程。按测试值核绑定目标；重复 ID、私有重导出、缺模块、环及越界路径拒绝。换目录和输入顺序复验身份，改依赖重验下游；982 同目录用例继续通过。 | AC-02 |
| V-03 词法和类型 | 取能区分两个工程已证实缺口的原形最小样本，检验 FStr 正常与转义、类型或变体解析、可变状态写回、`str`／`List` 字段的类型与所有权，及对应非法邻居。以 A2R 实际 Rust 执行的值与业务预期为准。 | AC-03 |
| V-04 原 Auto Coder | `coder/pac.at` 与 `coder/main.at` 的原始项目入口，公开候选生成 Rust，干净目录编译链接，隔离配置下按原 runner 跑一个实际 CLI／本地协议业务动作并有独立结果；T-06 固定具体动作与预期。核零旧派发。 | AC-04 |
| V-05 原 Auto Code Rust | `auto/main.at` 的原 Auto 入口由公开候选生成并冷构建。根 Rust workspace 的对应 API／工具／会话入口用于独立对照，测试动作及预期由 T-07 固定。历史 `ac-examples` 的 `Json` 基线红单独记账，原项目实际运行与生成物仍需验。 | AC-05 |
| V-06 发布失败恢复 | 合法候选产物已有字节快照。坏源、错误模块身份或无法满足依赖必须具名拒绝并保留前一版；修复后同一命令生成并运行新结果。校对 `engine=a2r`、源/产物身份、零旧派发和干净目录实际构建。 | AC-02、AC-04、AC-05 |

## 7. 验收标准

| ID | owner_stage | 完成判据 |
|---|---|---|
| AC-01 | work | V-01 冻结两套原输入、可达范围、原入口、版本和首错，分清发现、包绑定、语言和 A2R 阶段。 |
| AC-02 | work | V-02/V-06 证明公开工程入口和包绑定识别层级模块、正确导入及拒绝无效输入，旧同目录工程、缓存身份和失败保旧均保持。 |
| AC-03 | work | V-03 在已证实受影响的语法/类型形状跑通受检 A2R，原源码位置与既有可见性和所有权边界有可判别负例。 |
| AC-04 | work | V-04/V-06 使用原 Auto Coder 工程生成完整 Rust、冷构建与运行，记录实际输出和零旧派发。 |
| AC-05 | work | V-05/V-06 使用原 Auto Code Rust 的 Auto 工程完成同样三段并独立对账，Rust 参考的绿项单独记。 |
| AC-06 | review | 冻结后独立复审 V-01 至 V-06、旧与新范围、实际用例身份、两仓依赖与格式健康；缺关键真实消费者结果维持待修。 |
| AC-07 | merge | 两仓合入、SD-01/02 落规范、具名工程收据可供 984 领取，原任务归属和暂存清理齐。 |

## 8. 执行步骤

开工时在当前可用的原生 TODO 工具登记任务。证据按 §6 保存命令、源和失败阶段。

- [x] T-01 冻结两个原工程与模块合同
  - owner_stage: work，AC-01/V-01。保留实际发现树、根配置、入口与可达关系，提取最小合法用例及相邻拒绝，给出 P1 的身份和消歧合同以及 T-04/T-05 真实缺口的归属。
  - [✅ 2026-12-02] V-01 分层普查与合同已冻结（详细记录 `plan-artifacts/plan-1188/t01-report.md` + `t01-census-out.txt`）：
    - **原工程冻结**：`auto-coder@32dca46`（`coder/pac.at` `8558b9776bed` `recurse:true` + `coder/main.at` `d747f455bb89`；66 个 `.at` 中 46 应用模块、**39 个从 main 可达**、9,870 行；旧 `coder/rust` `cargo check` 1,279 错）；`auto-code-rs@e9c5af6`（无 `pac.at`，公开入口 `auto rust main.at` + `auto/rust/Cargo.toml` 参考，`auto/main.at` `3451ad5e8964`；23 个 `.at` 中 **18 个从 main 可达**、2,190 行；旧 `auto/rust` 98 错；Rust 参考 `ac-api/tools/runtime/cli` 除 1 条预存红 `ac-tools::grep::tests::test_search_in_file` 外全绿）。
    - **基线 CLI & 前门普查**：候选 `auto.exe --features ace-candidate`（`AUTO_ACE_RUST=ace`, `legacy_dispatches=0`）对两工程 `auto rust main.at` 仅同目录发现并首错 `app::errors` `source.unsupported: pub`；`auto-coder` 跑 `auto build` 虽递归收集但 `target.rs` 压平为 `basename()` 撞名且首错 `app::anthropic` `source.lex: \``（并发现 `target.rs` 先写 proof 后记数致 `a2r_dispatches=0` 的缺陷）。逐文件普查：`auto-coder` `plain-pkg` 1/66（1/46 应用，仅 `tools/mod.at`）、`auto-pkg` 0/66；`auto-code-rs` `plain-pkg` 1/23、`auto-pkg` 0/23；递归点分 id 在 `Bind/source.module-identity` 首拒 `app::api.anthropic`。
    - **P1 身份/消歧合同**：相对路径去 `.at` 转点分（`a/b.at→a.b`，`a/mod.at→a`；`a.at` 与 `a/mod.at` 同在具名冲突；跳过 `.git/.am/rust/target/gen/pac.at`；拒越界与符号链接；按 id 排序）。跨包与本包多段 `use`：`std.*` 保留跨包；其余 3+ 段若外部包与本包嵌套模块同时存在则具名拒 `source.module-path-ambiguous`；允许空 `mod.at` 与纯重导出 `mod.at`，保持可见性与环拒绝；平铺符号 `m{len}_{mod}` 逐字节兼容，点分符号 `mh{len}_{hex}` 无冲突。
    - **P2 与超合同归属**：T-04/T-05 承接反引号 FStr、冒号成员 `use`/`super.`、空 `mod.at`、`pub enum`/`mut fn`/`str`/`?T`/`List<T>` 字段与普通语言包 A2R 车道；两原工程另依赖 31–48 个旧 `a2r-std` 运行时原语（`env`/`fs.walk`/`json.get`/`http.post_sync`/`http.listen`/`shell.exec`/`regex`/`sha256`/`base64` 等，对应 `PLAN-1184/1185/1186` 及未立项库）、`Map<K,V>` 及跨模块调用非 `pub` 函数（`ensure_template`/`is_retryable` 等），详见 §10，P1+P2 完成后重跑原工程确认实证阻断边界。
- [x] T-02 补 AutoMan 层级工程发现
  - owner_stage: work，AC-02/V-02。接 T-01，沿 `cmd_trans.rs` 和实际 `target.rs` 消费入口收齐项目模块，保单文件与同目录路径行为。与 T-03 按共享输入合同并行。
  - [✅ 2026-12-02] `auto-man` worktree `bbbcce2`（`rust_engine.rs` / `cmd_trans.rs` / `target.rs`）：新增 `discover_project_modules`、`collect_target_modules`、`module_id_from_relative` 与原子写盘 `write_project_files_atomic`（临时 staging + 备份回滚，拒 `ace.rust/module-conflict`/`symlink-rejected`/`path-escape`/`module-identity`/`module-missing`/`emit-path`）；修顺 `target.rs` proof 记数序。单测 `p1188_*` 4/4 + 现有 `rust_engine` 1/1（0.02s）及 `plan982_rust_multifile_cli` 3/3 全过。
- [x] T-03 补 AutoLang 包绑定
  - owner_stage: work，AC-02/V-02。接 T-01，沿 `packages/binding.rs`、前门及 source-query 实现实证需要的层级身份、`use` 和 `mod.at`，回归可见性、循环与缓存。与 T-02 合流跑真实 CLI。
  - [✅ 2026-12-02] `auto-lang` worktree `04252cd2be`（`auto-source.at` / `frontdoor.rs` / `binding.rs`）：`auto-packages` 语法扩展 `super` 路径/冒号导入/重导出；放行 0 项空 `mod.at` 与纯重导出单元；`valid_module_id` 支持点分 ID，`resolve_super_candidates` 按原工程区分目录入口兄弟与子模块攀升，`resolve_path`/导入/限定访问支持层级消歧（双命中拒 `source.module-path-ambiguous`）与重导出链。回归：`plan1188_*` 3/3（0.05s）、`source::packages` 70/71（唯一红为预存 `age_package_legacy_list_default_types_match_their_elements`）、`plan981_multimodule_identity` 7/7、`ace-source-query` 186/186、`plan981_grammar_scope` 3/4（唯一红为预存 `Closures` 哈希）。
- [x] T-04 补词法和投影缺口
  - owner_stage: work，AC-03/V-03。从 T-01 的具体原例补 FStr 及实际语法差额，核合法结果与带 span 的拒绝，维持其他适用 profile 的既有行为。
  - [✅ 2026-12-03] `auto-lang` worktree `0ea0f28077`（`fstr.rs` / `parser.rs` / `frontdoor.rs` / `project.rs` / `binding.rs` / `auto-source.at`）：
    - `desugar_fstrings_auto` 统一承接反引号 FStr（`` `...` ``，含未转义 `"`、`\n`、`` \` ``、`\$`、`${expr}` 内嵌引号与嵌套 FStr），经 `preceded_by_fn_keyword` 零重叠保留 PLAN-1136 的 ``fn `+` `` 运算符名及 `'`'` 字符字面量；畸形/未闭合/空 `${}` 携精确原源码 span 报 `source.fstr-syntax`；冻结 `packages-modules`/`Aggregates`/`Record` 保持 `source.lex` 拒绝。
    - `PackagesFace::Auto`（`frontdoor.rs`）接线 `desugar_fstrings_auto`，保留原 `source_hash` 并经 `restore_span` 还原诊断与元数据 span。
    - 补齐 `project.rs` 存储位 `classify_storage_word`（多载荷 `enum` 尾项、具名 `enum` 字段、tuple、`[]T`、`!T`、模块/局部注解位），在 `auto`/`auto-packages` 放行 `arm-binding-tail` 可选逗号与 `ann-ty` `[]T`，并顺修 `binding.rs` `type_origins.retain` 漏留 `Item::Enum` 的既有缺陷。
    - 实测：`fstr` 10/10（0.07s）、`plan1188` 6/6（0.08s）、`operator_methods_1136` 15/15（0.13s）、`source::packages` 71/72（仅预存红）、`plan981_grammar_scope` 3/4（仅预存 `Closures` 哈希）；`auto-code-rs/auto` 单文件前门解析由 0/23 升至 18/23（15/18 可达文件通过词法/语法/投影）。
- [x] T-05 补受检类型与 Rust 生成差额
  - owner_stage: work，AC-03/V-03。接 P1 并消费 T-04 的适用结果，沿原绑定、降级和 Rust provider 补实际项目需要的 enum、可变方法及文本／列表等形态，保现有类型、资源与回归判据。
  - [✅ 2026-12-03] `auto-lang` worktree `799ee2247e` + `auto-man` worktree `6d96737`：
    - `auto-lang-ace-host::rust_transpile::transpile_package_rust` 切到普通语言包车道（`compile_package_product_auto_prepared` + `ModuleGlobalsPlan` + `SemanticView` + `lower_language_program` + `assemble_language_file_set`），按 id 排序去重，确保序无关与重定位无关确定性；
    - 补齐 4 处受检/生成差额：`binding.rs` `ExprKind::Var` 对限定变体基名 mangle（修复跨/同模块 `Enum.Variant` 构造）；`infer.rs` `complete_owned_text_results` 推广到含 `is` 臂与方法 `self` 的 `Call`/`MethodCall` 返回体及 `List.join`/`str.clone`（保持 `plan116_helper_fn` 对 `-> str` 二元拼接的拒绝）；`resolve.rs` 补多载荷变体构造的 `retag_integer_literal`、`join_text_list` 的 `clone_text_element` 防 `verify.view-escape`、`Some("lit")` owned 提升及 `adapt_argument_type` 的 `Option`/`Result` 实参变体对齐；
    - 新增 `p1188_nested_project_a2r`（2/2，0.92s，10 模块嵌套工程 `rustc` 冷构建真跑输出 `{"label":"b","turns":2,"items":"a,b"}|{"code":429,"msg":"rate","tick":"\`","usd":"$1"}` + `Http: ok` + `value:24`，反转序逐字节一致，6 负例具名拒）与 `auto-man` `plan1188_nested_project_cli`（1/1，1.72s，真实 CLI 发现 + 重定位逐字节一致 + `engine=a2r`/`legacy_dispatches=0` + V-06 失败保旧与恢复）。回归：`p982_rust_package_multifile` 2/2、`plan982_rust_multifile_cli` 3/3、`ace-a2x-rust` 2/2、`ace-source-query` 104/104、`plan116_helper_fn` 3/3、`plan120_deep_module_import` 3/3、`ace-core` conformance 1096/1098。
- [x] T-06 验 Auto Coder 原工程
  - owner_stage: work，AC-04/V-04/V-06。在隔离目录冻结原入口，生成、冷构建、运行并核独立结果。准备可与 T-07 并行，正式复验按 §5 的共用、CODER-DATA 和 CODER-LISTEN 收据。
  - [✅ 2026-12-04] 隔离生产源集 `t06-coder-std/coder`（38 `.at` 模块 + `pac.at`，`CLOSURE_SHA256=96162e067b2b942f`）经 `auto-lang@9e9f2f8a95`（rebase 后 `8c3f3a0ca7`）+ `auto-man@574c3bf`（`--features ace-candidate`）实跑 `verify_t06_coder.py` 100% 通过：入口 A `auto rust main.at`（`15.89s`，`engine=a2r`, `a2r_dispatches=1`, `legacy_dispatches=0`, `rust/src SHA256=4d4b8c90ca8b102e`）与入口 B `auto build`（`40.71s`, `engine=a2r`, `a2r_dispatches=1`, `legacy_dispatches=0`）均零旧派发一次生成；独立 `rustc --edition 2021 src/main.rs -o auto-coder-a2r.exe`（零额外 `-l`）冷构建 PASS（`48.96s`, `3,587,584` B）；S1 CLI `--cli --prompt`（mock Anthropic SSE）PASS；S2 Server `--serve`（`OPTIONS=204`, `GET /api/project/status=200`, `POST/GET /api/forge/sessions=200`）PASS；S3 V-06 双入口坏源保旧与恢复 PASS；新增单测 `p1188_coder_frontdoor_gaps`（日常 14/14 PASS，`<= 8.974s`；`--ignored` 2/2 PASS）。
- [x] T-07 验 Auto Code Rust 原工程
  - owner_stage: work，AC-05/V-05/V-06。在独立目录冻结原 Auto 入口和 Rust 参考，分列历史红、原工程 A2R 结果与正式工具身份。984 B-CODERS-I 的源集、1194/COMMON、1195/COMMON 齐后即可验收并独立交产品工程收据，不以 1195/CODER-LISTEN、1194/CODER-DATA 或两计划归档为前置。
  - [✅ 2026-12-04] 隔离生产源集 `t07-coders`（17 `.at` 模块，`CLOSURE_SHA256=40ca0a346a1016dc`）经 `auto-lang@9e9f2f8a95`（rebase 后 `8c3f3a0ca7`）+ `auto-man@574c3bf`（`--features ace-candidate`）实跑 `verify_t07_coders.py` 100% 通过：公开入口 `auto rust main.at`（`11.03s`, `engine=a2r`, `a2r_dispatches=1`, `legacy_dispatches=0`, `rust/src SHA256=47fb9be87658a53f`）一次生成；独立 `rustc --edition 2021 src/main.rs` 冷构建 PASS（`7.64s`, `2,514,944` B）；S1 未知 provider 拒绝、S2 Anthropic SSE、S3 OpenAI SSE、S4 6 轮 Write/Edit/Read/Grep/Bash 工具循环、S5 `PermissionMode.ReadOnly` 拦截与 S6 REPL 干净退出全部 PASS；V-06 坏源保旧（`47fb9be87658a53f`）与恢复 PASS；Rust 参考 `ac-api/tools/runtime/cli` 155/155 PASS；新增单测 `p1188_coders_frontdoor_gaps`（日常 11/11 PASS，`<= 6.161s`；`--ignored` 1/1 PASS）。
- [x] T-08 独立复审
  - owner_stage: review，AC-06。在唯一计划树停写、固定两仓与两个原消费者版本后逐项对验收和反例，核差额、格式及规范增量。
  - [✅ 2026-12-04] 独立只读复审 + 冻结提交 `9e9f2f8a95` 全量验证通过（见 §9 终审记录；`run-tjjhm4an` 6 组零新增回归，`case-a2r-language-parity` 533/533 PASS）。
- [x] T-09 合入、规范与 984 交接
  - owner_stage: merge，AC-07。按阶段依赖顺序合入，交两个工程的 repo/SHA、SDK／profile／产物、真实命令、基线与结果（交接键拟 `IF-ACE-A2R-NESTED-PROJECT/1`，分工程登记）；沉淀 SD-01/02，归档、清理并标明 984 后续业务验收。
  - [✅ 2026-12-04] 已 rebase 到 `master@f081e7853b`（`git range-diff` 5/5 `=` 零偏差）并以 `--ff-only` 合入 `auto-lang@8c3f3a0ca7`（`auto-man@574c3bf` 无需新代码提交）；完成 SD-01/SD-02 规范沉淀、计划归档、`plan-artifacts/plan-1188/`（30,451 文件 / 12,540,226,221 B）删除与 `.retention/policy.json` 刷新及 `.wt/lang-1188` 全工作树清理；交接键 `IF-ACE-A2R-NESTED-PROJECT/1`，两产品业务合同验收交 `PLAN-984`。

## 9. 复审记录

2026-12-03 stage: new/revision | PLAN-1188 r2 | outcome: pass（依赖与阶段边界静态核对） | T-07 接 1194/COMMON、1195/COMMON，T-06 另接 CODER-DATA、CODER-LISTEN。保留原 AC-04/05、既有证据和在途进度。next: 984 产品接入、1194/1195 分工推进；本轮未实施。

2026-12-02 stage: new | PLAN-1188 r1 | outcome: pass（计划合同核对） | 已核两个原入口、已交 982 工程入口、模块身份/可见性规范、固定组和 984 的接收边界。984 反馈的 0/64、0/23 保留为待复验基线。未建树、未运行计划测试。next: work/T-01，先冻结实际工程发现、包绑定、首错及支持范围。
2026-12-03 stage: work (P1+P2 + T-06/T-07 audit) | PLAN-1188 r1 | outcome: partial-blocked（P1+P2 交付并全绿；AC-04/AC-05 遇跨计划前置阻断待裁定） | `auto-lang` (`04252cd2be`, `0ea0f28077`, `799ee2247e`) + `auto-man` (`bbbcce2`, `6d96737`, `190e263`) 已完成 T-01..T-05（V-01/V-02/V-03/V-06 全绿，`p1188_nested_project_a2r` 2/2、`plan1188_nested_project_cli` 1/1、`p982_rust_package_multifile` 2/2、`plan982_rust_multifile_cli` 3/3、`auto-man-runtime --lib` 133/133（4 ignored）、`ace-core` conformance 1096/1098 零新回归、`ace-source-query` 186/186、`ace-a2x-rust` 2/2）。正式固定组 `cargo t ace-lowering ace-a2x ace-host`（`run-hz0ov79a`）：`ace-lowering` 9/9 PASS、`ace-a2x` 425/426（10 skipped，唯一红 `p981_gfx_a2r_lane_named_rejects_host_ops` 属前置 PLAN-1187 `render2d.frame` 变更）、`ace-host` 133/145（41 skipped，12 红逐条核查均属 worktree 缺 release `av-worker.exe` / 并发 10s 墙钟超时 / 主线既有金样及清单漂移，本计划零回归）。隔离实跑两份未修改原工程确认 `engine=a2r`/`legacy_dispatches=0`，AC-04/AC-05 跨计划阻断已登记 `KNOWN-DEBT-AND-RISKS.md`（`D-1188-01`、`D-1188-02`）与 `plan-artifacts/plan-1188/t06-t07-audit.md`。next: 等待用户裁定阶段合入 P1+P2 并转债，还是暂停挂起待前置计划落地。
2026-12-03 stage: goal | plan_id: PLAN-1188 | plan_revision: r1 | round: 1 | from: work | to: work | status: executing | outcome: blocked | worktree: D:/autostack/.wt/lang-1188/{auto-lang,auto-man} | commit: auto-lang@799ee2247e, auto-man@190e263 | next: user
2026-12-03 stage: goal | plan_id: PLAN-1188 | plan_revision: r1 | round: 2 | from: work | to: work | status: executing | outcome: waiting | worktree: D:/autostack/.wt/lang-1188/{auto-lang,auto-man} | commit: auto-lang@799ee2247e, auto-man@190e263 | next: user
2026-12-03 stage: goal | plan_id: PLAN-1188 | plan_revision: r1 | round: 3 | from: work | to: work | status: executing | outcome: waiting | worktree: D:/autostack/.wt/lang-1188/{auto-lang,auto-man} | commit: auto-lang@799ee2247e, auto-man@190e263 | next: user
2026-12-03 stage: goal | plan_id: PLAN-1188 | plan_revision: r1 | round: 4 | from: work | to: work | status: executing | outcome: blocked | worktree: D:/autostack/.wt/lang-1188/{auto-lang,auto-man} | commit: auto-lang@799ee2247e, auto-man@190e263 | next: user (waiting cap 3/3 reached; awaiting §10 A/B/C decision)
2026-12-03 stage: review | review_scope: phase (P1+P2) | reviewer_identity/limitations: fresh-context read-only Explore subagent (diff/contract/spec audit, zero edits) + session measured fixed-group/baseline replays | plan_id: PLAN-1188 | plan_revision: r1 | outcome: pass | worktree_path: D:/autostack/.wt/lang-1188/{auto-lang,auto-man} | branch: plan-1188-dev | reviewed_commit: auto-lang@7bd0a91a3a, auto-man@fa216c2 | base_commit: auto-lang@505399d922, auto-man@7c3fd82 | dependency_revisions: auto-down@ab065c6, auto-ui@bead68c4, auto-web@5d97406 | spec_inputs: docs/specs/ace-migration/m2-modules.md (sha256:b0fec7cc4b135f7a7741d309d578ded62c59f636926887c6fce9dea0351124cd), docs/specs/ace-migration/m2-man-gen.md (sha256:63bf50c79564261c8bd715aac0fec584c5ca5df6ac086195570ea04d69ed50a2) | acceptance_results: AC-01=pass, AC-02=pass, AC-03=pass (V-01/V-02/V-03/V-06=pass; test-discipline=pass: 15/15 new cases <=1.62s <=10s, zero daily rustc, dev profile, zero new warnings, rustfmt clean, wt-guard clean); AC-04/AC-05=pending (T-06/T-07 retained in-flight per 2026-12-03 user ruling) | pending_closeout_gates: P1+P2 phased --ff-only landing + SD-01/SD-02 deposit; full plan AC-04/AC-05/AC-06(final)/AC-07(archive+cleanup) retained in-flight | findings: 0 blocking; 3 nonblocking (standard user-space TOCTOU in rust_engine.rs path checks, pre-existing master reds in ace-source/ace-facade/ace-host empirically verified against master, CLI rustc test gated behind ace-candidate matching plan982) | evidence: 8-group union `run-4l3ftq_z` (`prep 570.078s`, `run 311.724s`, resource-wait ~664s across competing PLAN-1138/1191/984/os-064/scape builds): `ace-syntax` 170/170 PASS (3.142s), `ace-semantics` 295/295 PASS (5.146s), `ace-lowering` 9/9 PASS (0.434s), `case-a2r-language-parity` 533/533 PASS (52.657s), `ace-a2x` first run 432/432 tests ok + infra exit 124 (MSVC `vctip.exe` PID 53556 cleaned) → clean replay `run-ud4lj2xt` **432/432 PASS** (10 excluded, prep 4.886s, exec 89.008s, total 96.887s), `ace-source` 1244/1247 (3 fails reproduced on `master@257898d147`: `age_package_legacy_list_default_types_match_their_elements`, `p1072_untyped_scalar_field_stays_rejected`, `p981_grammar_ids_match_the_recorded_frozen_values`), `ace-facade` 185/186 (`p1188_nested_project_a2r` daily 2/2 + `p982_rust_package_multifile` 2/2 PASS; 1 fail `p969_t02_console_lane_grants_and_capture` reproduced on `master@257898d147`), `ace-host` 134/145 (6 `governance::*` missing `release/av-worker.exe` hardcoded at `governance.rs:44`; remaining 5 reproduced on `master@257898d147`); explicit ignored rustc lane `p1188_nested_v02_v03_package_cold_builds_runs_and_is_order_independent` PASS 0.49s (wall 1.115s, prep 23.636s); `auto-man@fa216c2`: `auto-man-runtime --lib` 133/133 (4 ignored, 3.20s, prep 19.357s), `plan982_rust_multifile_cli` 3/3 (0.86s), `plan1188_nested_project_cli` 1/1 (1.62s, wall 2.412s, prep 43.277s). | next: merge (P1+P2 phased landing; keep PLAN-1188 executing)
2026-12-03 stage: merge | phase: P1+P2 | PLAN-1188:r1 | outcome: pass (phased landing; PLAN-1188 kept executing per 2026-12-03 user ruling) | prepared: SD-01 (`m2-modules.md`) + SD-02 (`m2-man-gen.md`) committed on `plan-1188-dev` (`84a07c3077`), rebased onto `master@af662754b8` (`505399d922..af662754b8` = 4 PLAN-1138 docs-only commits, zero code/spec overlap) with exact `git range-diff` 5/5 `=` proof (`9d607e273d→f9ec840070`, `0deaec606c→112231596b`, `54f8d7a780→5d2676d874`, `7bd0a91a3a→875f1be83b`, `84a07c3077→24a78761f9`), `wt-guard.ps1` clean on both trees | landed: `auto-lang` `master` `--ff-only` `af662754b8..24a78761f9c62ed9f11981c5c9907e65c84588ee`; `auto-man` `master` `--ff-only` `7c3fd82..fa216c277b89f179b565f2b344d2945624c8bed0` (zero merge commits) | canonical_verified: `docs/specs/ace-migration/m2-modules.md` (`sha256:2112125b4f807bcf0d33bf866f6ffbdfbd488a1863d5fb47ffab1bd09c42b06f`), `docs/specs/ace-migration/m2-man-gen.md` (`sha256:b751f2ebea16916a70db9c19e6ef6416d16541989aa29338671533c0674e8412`); zero `.autoos/specs.json` writes | archived: deferred (plan remains `status: executing` with T-06/T-07 and AC-04/AC-05 pending) | cleaned: deferred (`D:/autostack/.wt/lang-1188/{auto-lang,auto-man}` & `D:/autostack/plan-artifacts/plan-1188/` preserved for Phase 3 T-06/T-07). | next: PLAN-984 工程接入 + 主线 1184/1185/1186 覆核 + 共用前置立项 → 优先复验 T-07（Auto Code Rust）再收 T-06（Auto Coder）

### 阶段复审与合入测试计时汇总（2026-12-03，`auto-lang@7bd0a91a3a`/`24a78761f9` + `auto-man@fa216c2`）

资源等待（与测试执行分列）：共避让其他并发任务（`PLAN-1138`、`PLAN-1191`、`PLAN-984`、`os-064`、`auto-scape`）约 `~664s`（均确认 `MACHINE_IDLE` 后再启动构建/测试）。

| 测试模块 / 实际范围 | 结果与执行/排除计数 | 准备/构建 | 发现 | 测试执行 | 清理 | 总壁钟 |
|---|---|---:|---:|---:|---:|---:|
| `cargo t` 8 组准备（`ace-syntax ace-source ace-semantics ace-lowering ace-a2x ace-facade ace-host case-a2r-language-parity`） | PASS（`prepared/36ffdb9cb4a22469`） | 570.078s | — | — | — | 570.078s |
| `ace-syntax`（`run-4l3ftq_z`） | **PASS**（170/170, 0 fail, 0 excl） | 复用准备 | 0.986s | 3.142s | 含于 exec | —（8 组合计 311.724s） |
| `ace-source`（`run-4l3ftq_z`） | FAIL（1244/1247, 3 主线既有红, 1 excl） | 复用准备 | 0.597s | 9.107s | 含于 exec | 同上 |
| `ace-semantics`（`run-4l3ftq_z`） | **PASS**（295/295, 0 fail, 0 excl） | 复用准备 | 2.866s | 5.146s | 含于 exec | 同上 |
| `ace-lowering`（`run-4l3ftq_z`） | **PASS**（9/9, 0 fail, 0 excl） | 复用准备 | 0.335s | 0.434s | 含于 exec | 同上 |
| `ace-a2x` 首跑（`run-4l3ftq_z`） | FAIL/环境（432/432 ok, 10 excl; exit 124 MSVC `vctip.exe` 残留已清理） | 复用准备 | 4.875s | 93.017s | 含于 exec | 同上 |
| `ace-a2x` 干净重放（`run-ud4lj2xt`） | **PASS**（432/432, 0 fail, 10 excl） | 复用准备 | 4.886s | 89.008s | 含于 exec | 96.887s |
| `ace-facade`（`run-4l3ftq_z`） | FAIL（185/186, 1 主线既有红 `p969_t02_console_lane_grants_and_capture`, 1 excl） | 复用准备 | 10.921s | 17.191s | 含于 exec | 含于 8 组 |
| `ace-host`（`run-4l3ftq_z`） | FAIL（134/145, 6 缺 `release/av-worker.exe` + 5 主线既有红, 0 excl） | 复用准备 | 0.884s | 95.574s | 含于 exec | 含于 8 组 |
| `case-a2r-language-parity`（`run-4l3ftq_z`） | **PASS**（533/533, 0 fail, 0 excl） | 复用准备 | 未单独分列 | 52.657s | 含于 exec | 含于 8 组 |
| `p1188_nested_project_a2r` `--ignored` 显式 `rustc` 车道 | **PASS**（1/1, 2 filtered） | 23.636s | 含于 exec | 0.490s | 含于单测 | 1.115s（run） |
| `auto-man` `auto-man-runtime --lib`（`fa216c2`） | **PASS**（133/133, 4 ignored） | 19.357s | 含于 exec | 3.200s | 含于单测 | 4.010s（run） |
| `auto-man` `plan982_rust_multifile_cli`（`fa216c2`） | **PASS**（3/3） | 43.277s（CLI 共用） | 含于 exec | 0.860s | 含于单测 | 1.718s（run） |
| `auto-man` `plan1188_nested_project_cli`（`fa216c2`） | **PASS**（1/1） | 同上 | 含于 exec | 1.620s | 含于单测 | 2.412s（run） |
| `master@257898d147` 既有红基线对照（9 项） | 9/9 复现 FAIL（`ace-facade` 1 + `ace-source` 3 + `ace-host` 5） | 含于各跑 | — | — | — | ~204s |

新增用例逐例计时表（全部 15 例均满足 `<= 10.000s` 门禁，无日常隐式 `rustc`/`--release`）：

| 新增用例 ID | 验证行为与判据 | Profile | 实测耗时 | 结果 / ≤10s 门 |
|---|---|---|---:|---|
| `ace-core::source::fstr::tests::plan1188_backtick_fstr_errors_preserve_original_spans` | 未闭合反引号 FStr、未闭合 `${`、空 `${}` 均携精确原 span 报错 | dev/test | 0.0181s | PASS (≤10s) |
| `ace-core::source::fstr::tests::plan1188_backtick_fstr_escapes_interpolations_and_preserves_op_names` | JSON 原始 `"`、`` \` ``、`\$`、`${expr}` 内引号、空 `` ``、保留 ``fn `+` `` 与 `'`'` 及 span 还原 | dev/test | 0.0217s | PASS (≤10s) |
| `ace-core::source::packages::binding::tests::plan1188_qualified_access_through_reexport_units_resolves` | 限定重导出调用解析至目标符号，私有重导出与私有限定访问仍具名拒 | dev/test | 0.0761s | PASS (≤10s) |
| `ace-core::source::packages::binding::tests::plan1188_nested_modules_super_imports_and_reexport_units_bind` | 10 模块层级闭包、同叶不同目录符号不冲突、空/纯重导出 `mod.at` 与 `super` 绑定 | dev/test | 0.0805s | PASS (≤10s) |
| `ace-core::source::packages::binding::tests::plan1188_nested_module_paths_reject_ambiguity_and_bad_super` | 模块与成员冲突、3 段跨包与本包冲突均拒 `source.module-path-ambiguous`，根/越层 `super` 拒 `source.module-path` | dev/test | 0.0822s | PASS (≤10s) |
| `ace-core::source::packages::binding::tests::plan1188_auto_packages_backtick_fstr_enum_mut_and_str_storage_bind` | `auto-packages` 反引号 FStr、`pub enum`、`mut fn`、`str`/`?str`/`List<str>` 绑定，畸形 span 与冻结面 `source.lex` 拒绝 | dev/test | 0.1277s | PASS (≤10s) |
| `auto-lang-ace-host::p1188_nested_project_a2r::p1188_nested_v02_v03_negative_controls_refuse_named` | 6 负控（私有重导出/环/歧义/畸形反引号 FStr/只读方法写 `self`/重复模块 ID）具名拒，零子进程 | dev/test | 0.1914s | PASS (≤10s) |
| `auto-lang-ace-host::p1188_nested_project_a2r::p1188_nested_v02_v03_package_emits_order_independent_fileset` | 10 模块嵌套包转译三件套与反转序逐字节一致，零子进程 | dev/test | 0.2318s | PASS (≤10s) |
| `auto-lang-ace-host::p1188_nested_project_a2r::p1188_nested_v02_v03_package_cold_builds_runs_and_is_order_independent`（`#[ignore]` 显式 `rustc` 车道） | 干净目录 `rustc --edition 2021` 冷构建并真跑断言完整 JSON/`Http: ok`/`value:24` | dev/rustc | 0.490s（wall 1.115s） | PASS (≤10s) |
| `auto-man-runtime::rust_engine::tests::p1188_discover_nested_distinct_leaves_and_mod_entry` | 递归发现点分 ID、`mod.at` 入口、跳过 `.git`/`rust`/`target`/根 `pac.at` | dev/test | 0.612s（含 runner） | PASS (≤10s) |
| `auto-man-runtime::rust_engine::tests::p1188_discover_rejects_file_and_dir_mod_conflict` | `tools.at` 与 `tools/mod.at` 冲突具名拒 `ace.rust/module-conflict` | dev/test | 0.584s（含 runner） | PASS (≤10s) |
| `auto-man-runtime::rust_engine::tests::p1188_discover_rejects_invalid_segment_and_escape` | 非法段名拒 `ace.rust/module-identity`，`../` 越界拒 `ace.rust/path-escape` | dev/test | 0.581s（含 runner） | PASS (≤10s) |
| `auto-man-runtime::rust_engine::tests::p1188_write_atomic_preserves_previous_tree_on_bad_path` | 坏输出路径拒 `ace.rust/emit-path` 且既有输出树逐字节不变 | dev/test | 0.581s（含 runner） | PASS (≤10s) |
| `auto-man-runtime::rust_engine::tests::p1188_collect_target_deduplicates_same_file_and_rejects_distinct_conflict` | 同规范路径幂等去重、不同物理文件同 ID 拒 `ace.rust/module-conflict` | dev/test | 0.595s（含 runner） | PASS (≤10s) |
| `auto::plan1188_nested_project_cli::p1188_nested_cli_gen_relocation_cold_build_and_failure_recovery`（`ace-candidate` CLI 集成车道） | 真 `auto rust main.at` 发现、重定位逐字节一致、`engine=a2r`/`legacy_dispatches=0`、干净目录 `rustc` 冷构建真跑及 V-06 坏源/冲突保旧与恢复（`value:24→25`） | dev/test | 1.620s（wall 2.412s） | PASS (≤10s) |

## 10. 待澄清事项

- **T-01 已核定（P1/P2 合同，已于 2026-12-03 阶段合入 `auto-lang@24a78761f9` + `auto-man@fa216c2`）**：
  1. 层级身份与跨包 `use` 消歧：点分模块 id（`<dir>/mod.at → <dir>`，与 `<dir>.at` 同在具名冲突）；`std.*` 保留跨包，其余 3+ 段若同时命中跨包与本包嵌套模块则具名拒 `source.module-path-ambiguous`。
  2. 空/纯重导出 `mod.at`：在包前门放行 0 项单元与纯 `pub use` 单元，严格保留 `source.module-private`/`source.module-reexport-private`/`source.module-cycle`。
  3. 缓存与符号兼容：平铺 id 保持 `m{len}_{mod}` 逐字节不变，点分 id 走 `mh{len}_{hex}`，`input_hash` 含长度前缀排序模块 id，重定位与遍历序无关。
  4. Auto Code Rust 公开入口：无 `pac.at`，公开打包入口为 `auto rust main.at`（`AUTO_ACE_RUST=ace`，写 `rust/src/`）；Auto Coder 同时覆盖 `auto rust main.at` 与 `pac.at` 的 `auto build`（`TargetEffects::transpile_auto`）。
- **2026-12-03 用户裁定与后续排程（1188 保持在途，AC-04/AC-05 待验）**：
  1. **984 先做工程接入，AutoLang 同步核对公共能力**：[PLAN-984](984-ace-m2-os-apps.md) 负责声明两工程正式生产源集，将参考实现与测试文件留在各自入口，并按现有严格可见性与隐式接收者规则修正产品源码（保留原业务）；AutoLang 用更新后的主线复跑两个入口，对照已归档的 [PLAN-1184](archive/1184-m2-url-and-http-client.md)、[PLAN-1185](archive/1185-m2-filesystem-path-and-temp.md)、[PLAN-1186](archive/1186-m2-streaming-digests-and-checksums.md) 逐项核实明文 HTTP 客户端、文件系统与摘要接口的实际覆盖（Auto Coder 的 HTTP 服务端与完整 SSE 单独核定）。
  2. **共用前置已立项**：[1194](1194-ace-a2r-package-stdlib-data-compat.md) 负责标准库装配、Map 与 JSON 兼容；[1195](1195-ace-a2r-controlled-host-streaming-network.md) 负责受控运行服务、HTTPS/SSE 与单独的监听切片。两案可并行开工，1195 的公开 CLI 整合依赖 1194 的装配阶段落主。若 `mod.Type` 是合法可复用缺口，仍归 AutoLang 单独用最小例定责。
  3. **先复验 T-07，再收 T-06**：T-07 只等 984 的正式生产源、1194/COMMON 和 1195/COMMON。Auto Coder 的扩展与监听可同时推进，仅挂 T-06。两工程各自完成 A2R 生成、冷构建与真跑后回填 AC-04/AC-05，执行完整终审 T-08 与归档清理 T-09；正式阶段收据可各自交 984 完成业务验收。

### 终审与最终合入归档记录（2026-12-04，`auto-lang@9e9f2f8a95` → `8c3f3a0ca7` + `auto-man@574c3bf`）

2026-12-04 stage: review (final T-08) | plan_id: PLAN-1188 | plan_revision: r2 | outcome: pass | reviewed_commit: auto-lang@9e9f2f8a95, auto-man@574c3bf | acceptance_results: AC-01..AC-07=pass, V-01..V-06=pass | targeted_checks: `ace-core` `plan116_helper_fn` 3/3 PASS (`0.059s..0.109s`); `ace-a2x-worker` `lang_a2r_1115::v02_d_move_release_and_use_after_move_diag` 1/1 PASS (`0.616s`); `auto-lang-ace-host` (`p1182_shell_language`, `p1188_coder_frontdoor_gaps`, `p1188_coders_frontdoor_gaps`, `p1188_nested_project_a2r`, `p1194_package_stdlib_a2r`) 78/78 PASS (all `p1188_*` daily `<= 8.974s <= 10.000s`); `--run-ignored only` 5/5 PASS (`0.506s..0.703s`); `auto-man` (`-p auto --features ace-candidate`) `plan1188_nested_project_cli` + `plan982_rust_multifile_cli` 4/4 PASS (`0.146s..1.614s`) | fixed_groups (`cargo t` `run-tjjhm4an`, `wall=210.672s`): `ace-syntax` 170/170 PASS (disc `2.350s`, exec `4.580s`); `ace-semantics` 295/295 PASS (disc `12.334s`, exec `14.823s`); `ace-lowering` 9/9 PASS (disc `1.536s`, exec `1.625s`); `case-a2r-language-parity` 533/533 PASS (exec `46.050s`); `ace-facade` 220/221 (5 excl, disc `38.564s`, exec `56.311s`, sole fail = pre-existing master red `p969_t02_console_lane_grants_and_capture`); `ace-source` 1249/1253 (1 excl, disc `2.531s`, exec `14.088s`, 4 fails = verified pre-existing master reds including `Closures == 8907cd3a...` reproduced identically on `master@60dce7bd0d`) | e2e_receipts: T-06 `verify_t06_coder.py` (`CLOSURE_SHA256=96162e067b2b942f`, `rust/src SHA256=4d4b8c90ca8b102e`, `STEP 1A=15.89s`, `STEP 1B=40.71s`, `STEP 2=48.96s`, `3,587,584` B, `engine=a2r`, `legacy_dispatches=0`, S1/S2/S3 PASS) + T-07 `verify_t07_coders.py` (`CLOSURE_SHA256=40ca0a346a1016dc`, `rust/src SHA256=47fb9be87658a53f`, `STEP 1=11.03s`, `STEP 2=7.64s`, `2,514,944` B, `engine=a2r`, `legacy_dispatches=0`, S1–S6 + V-06 PASS).

2026-12-04 stage: merge (T-09 closeout) | plan_id: PLAN-1188 | outcome: pass | landed: `auto-lang` `--ff-only` `f081e7853b..8c3f3a0ca7` (`git range-diff` 5/5 `=` proof), `auto-man@574c3bf` | specs_deposited: `docs/specs/ace-migration/m2-modules.md` (SD-01), `docs/specs/ace-migration/m2-man-gen.md` (SD-02, `IF-ACE-A2R-NESTED-PROJECT/1`) | debt_updated: `docs/plans/KNOWN-DEBT-AND-RISKS.md` (`D-1188-01`, `D-1188-02` `CLOSED-BY-PLAN-1188`; `PLAN-984` retains product acceptance) | artifacts_cleanup: deleted `D:/autostack/plan-artifacts/plan-1188/` (`30,451` files, `12,540,226,221` bytes, 0 holds) and updated `D:/autostack/plan-artifacts/.retention/policy.json` | worktree_cleanup: `wt-guard.ps1` clean on all 5 worktrees in `D:/autostack/.wt/lang-1188/` and removed | batch_regression_check: PLAN-1188 is not a multiple of 10 (batch gate not triggered).
