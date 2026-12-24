---
plan_id: PLAN-1441
status: archived
feature_name: "M5 · AACE 模块依赖、装配来源与反向依赖检查"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 5
total_steps: 5
---

# [PLAN-1441] M5 · AACE 模块依赖、装配来源与反向依赖检查

## 0. 变更摘要

从 Cargo 的实际解析、生成前端装配产物和宿主调用点生成可复核的依赖图，给 M5 拆分和 M6 服务边界提供依据。新增检查命令和反例，不搬 crate。

## 1. 目标

在相同提交与选项下可重复回答某个模块为何进入运行或构建闭包、由谁调用、能否去掉。违反既有方向时，命令给出起点、终点、具体路径和失败原因。

## 2. 架构方案

分别计算 Cargo 依赖、Auto 模块导入及宿主服务调用。以包 ID、装配模块名和具名调用点连接三者，保留边的来源。解析不出或缺少来源的边进入缺口清单，禁止把它们解释为无依赖。

## 3. 技术栈

Python 3 标准库、Cargo metadata/tree、1438 真实装配目录、源码位置核对。仅添加只读分析和隔离测试。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [当前契约](../../specs/auto-ac/aac-service-boundary.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../../design/strategy/v06-m5-delivery-roadmap.md#spark)

`scripts/split-closure.py` 服务既有拆分核对。`crates/source-cte/Cargo.toml` 列出 `ace-source-query`、`ace-av-core` 等允许的依赖并禁止反向依赖 `ace-av` 和 `ace-native`。`crates/auto-host-runtime` 是中立门面，`crates/auto-lang-ace-host` 提供实际实现。Cargo 无法独自说明 `tests/aac-syntax/src/m4_profiles.rs` 装配后的 Auto 模块和运行时注册。

**并行边界。** 独占新增脚本、装配读取示例、用例和说明。读取 [1438](../../reports/plan-1438.md) 的闭包。1439 退役的工具不再作为活跃构建边。无需 1430、1432 或 1442 的新增输出。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。优先并行于 1442。按真实调用列 RACE 与 AACE、工具与运行依赖的归属，标出实现选择应透传到的入口。异机目标只核声明和依赖方向。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

## 5. 详细设计

1. 新增 `scripts/aace-module-dependencies.py`。同时保留声明条件和解析出的边，按 normal、build、dev、特性及宿主和目标分类。以两宿主 crate、`ace-source-query`、`ace-source-cte`、`ace-av` 和前端装配工具为根，列出可达的仓内路径。固定参数、配置和锁，排序并规范化路径，分开记录实际解析与未启用项。
2. 由真实 `prepare-m4-profile` 生成 `aac` 和 `auto-plain`，由新增的 `tests/aac-syntax/examples/m5-module-inputs.rs` 调用 `reopen_assembled_profile` 既有校验后读取九个模块与清单。按模块标识解析实际 `use app`，排除注释和字符串，区分外部注入、缺项、重名及未支持的导入形式。对照真实 AV 装配，绝不以源码目录同名文件补缺。
3. 新增 `docs/guides/aace-module-dependencies.md` 维护小型调用点清单。逐条核实 Auto 与 Rust 间生成、项目检查、语义查询、编译期调度、执行、结果准入的入口、所有模块、运行位置和替代条件。注明实现选择的调用边界，区分参考工具、验证依赖、运行必需、待判。检查原有分层规则，输出可复现的违规链及 M5 拆分优先级，完整图仅放材料目录。

交付时在上述路线回填提交、已验证的调用者、剩余接入和 M8.5 适用项，单独标明研发线与产品线的适用范围。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` | 局部服务约束 → 可验证的调用方向及依赖类别 | 拆分前先定位真实调用及隐式装配 | AC-01、AC-02 |

## 6. 测试设计

以下为 Spark Linux ARM64 待执行项。work 与 review 运行定向验证和受影响完整组，merge 按冻结差异核最终并集。记录实际输入、命令、首败、重放、发现与执行数、排除原因及耗时。空集、平台阻断和未执行均不计通过。

`cargo metadata --offline --locked --format-version 1` 和 `cargo tree --offline --locked -p ace-source-cte -e normal`。两配置分别执行 `cargo run --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile -- aac "$P/aac"`（第二次替换配置和目录）。执行 `cargo build --offline --locked -p ace-aac-syntax-conformance --example m5-module-inputs` 供脚本读取已核闭包。拟交 `python3 scripts/aace-module-dependencies.py --assembled "$P/aac" --assembled "$P/auto-plain" --check` 及 `python3 scripts/test_aace_module_dependencies.py`。`cargo t ace-aac-frontend` 核真实重开。若触及查询或执行实现需重新确认范围并补 `case-ace-source-query-934`、`case-ace-source-cte-936`。

| ID | 输入与实际路径 | 独立预期和反控 |
|---|---|---|
| V-01 | 从干净专树连续两次生成图，与实际 tree、两个装配清单和选定源码调用点逐项对照 | 稳定输出相同。`ace-source-cte → ace-source-query`、`ace-av-core` 合法，测试依赖未计产品运行必需。换根目录后相对路径仍成立 |
| V-02 | 在材料副本中分别插入 `ace-source-cte → ace-av`、经中间包到 `ace-native`、`ace-source-query → ace-source-cte` 及中立门面回依赖宿主实现。保留合法对照 | 解析器已拒的环保留原错，能解析的反向边由命令报完整路径并非零退出。只去掉检查条件时，至少一个可解析反例须失败 |
| V-03 | 从合法装配副本删除被引用模块、交换同名异配置内容，独立测注释中的假导入、真实缺失导入和失效调用点 | 先区分装配拒绝和图检查拒绝。合法装配可执行。伪导入无边，缺边或过期映射不能输出完整通过，修复后恢复 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 证明真实依赖、条件、反向路径可区分，覆盖合法和违规链。
- AC-02 · work · V-03 证明装配和调用点有独立来源，交出含所有者、去留理由及后续验证方式的清单。
- AC-03 · review · 独立复核 AC-01、AC-02 的真实调用、负控和兼容边界，核格式、告警、遗漏与 SD-01。
- AC-04 · merge · Spark 冻结复验通过，回填研发提交、规范和 M8.5 适用项，按仓规归档清理。

## 8. 执行步骤

确认后在 Spark 显式从含基线的 `aace-dev` 建 `plan-1441-dev` 专树 `~/.codex/worktrees/lang-1441/auto-lang`，记录实际起点和差额。跨仓用真实同级检出，禁用链接。登记 `P=~/autostack/plan-artifacts/plan-1441`，验证副本与输出仅放该目录。计划状态在 Spark `master` 维护。

- [x] T-01 · work · 在新增 `scripts/aace-module-dependencies.py` 提取实际 Cargo 边，以 tree 和调用点比对。V-01，AC-01。
- [x] T-02 · work · 接 T-01，在同一脚本加分层规则，新建 `scripts/test_aace_module_dependencies.py` 验真反例。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，在 `tests/aac-syntax/examples/m5-module-inputs.rs` 接入两套装配和负控，补 `docs/guides/aace-module-dependencies.md` 中的所有者和替换条件。V-01～V-03、§6 固定组，AC-01、AC-02。
- [x] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [x] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1441 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1441 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

2026-12-24 · stage: work · PLAN-1441 r2 · outcome: done · next: review / T-04。Spark Linux ARM64（`aarch64-unknown-linux-gnu`，rustc 1.100.1，cargo 1.100.1）。

- **专树与起点**：`~/.codex/worktrees/lang-1441/auto-lang`，分支 `plan-1441-dev`，自 `aace-dev@68a8f25d8` 显式建树（含调查提交 `c0db8f28f`，差额为 1440 的三个文档与检查命令提交 `372e95cb9`、`c28e4bd95`、`68a8f25d8`）。计划簿基线 `master` 已前进到 `fb8ae30e9`，未用 `new-wt-group.sh`。未建符号链接；无兄弟仓 worktree（装配走夹具模式，不需要 `auto-parser@8125b5c` 的检出）。材料目录 `~/autostack/plan-artifacts/plan-1441`，已在 `.retention/policy.json` 登记为 active。
- **提交**（`plan-1441-dev`）：`ad515ad02` 检查命令、示例、测试、指南与 SD-01；`16ab37fbb` `--assembled` 接受裸目录并去掉图中的机器路径；`9adad639f` normal、build、dev 三类闭包分开遍历。冻结提交 `9adad639f`。
- **新增文件**：`scripts/aace-module-dependencies.py`、`scripts/test_aace_module_dependencies.py`、`tests/aac-syntax/examples/m5-module-inputs.rs`、`docs/guides/aace-module-dependencies.md`。修改：`docs/specs/auto-ac/aac-service-boundary.md`（SD-01 一节，已在专树备好待复审；merge 发布）。`Cargo.lock`、既有测试与 `m4_profiles.rs` 零改动。
- **实测事实**：
  - cargo 1.100.1 下，`ace-source-cte`、`ace-source-query`、`auto-host-runtime` 与其禁止到达的 crate 之间，任何产品类反向边（normal、build、目标专属 `cfg(target_arch = "aarch64")`、经中间包、中间包再以 build 依赖转接）都被解析器以 `cyclic package dependency` 拒绝。唯一能解析的是 dev 类反向边（副本自身的锁文件需更新一次）。因此四条规则对全部依赖类别判定，dev 类命中在路径上标出类别。
  - 六个根的仓内闭包里没有 build 类边，也没有目标专属的仓内边，所以 normal 与 build 计数相同。
  - `ace-source-cte` 的 normal 闭包与 `cargo tree` 的 40 条仓内边完全相等；全仓声明但未启用的依赖 12 项，按启用特性单列。
  - 装配闭包：`profile_identity` 在闭包内没有调用者；`paged`、`semantic_frontend`、`semantic_tree` 两配置逐字节相同，生成五模块与 `profile_identity` 随配置变化。Auto 侧跨到 Rust 只有 `std.*` 注入和 `app.client.exchange` 两类，仓内没有 Auto 直接调用 `ace-source-query` 的入口。
  - 该源码 profile 不接受块注释（`source.unsupported: block comment is not part of this source profile`）；文本扫描仍通用处理块注释。
- **本会话实际验证**（冻结提交 `9adad639f`，debug/test 档）：

| Test module / actual scope | Result and executed/excluded counts | Preparation/build | Discovery | Tests | Cleanup | Total wall time |
|---|---|---:|---:|---:|---:|---:|
| `cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-module-inputs` | PASS（首次冷编译 4 个编译错误退出 101，修正后通过；示例零告警） | 冷编译 `35.22s`，末次 `5.02s` | n/a | n/a | n/a | 同左 |
| `cargo metadata --offline --locked --format-version 1` + `cargo tree --offline --locked -p ace-source-cte -e normal` | PASS（退出 0） | `0.30s` + `0.15s` | n/a | n/a | n/a | `0.45s` |
| `prepare-m4-profile aac` / `auto-plain` | PASS（`source=fixture`，各 9 文件） | `0.21s` / `0.15s` | n/a | n/a | n/a | 同左 |
| `python3 scripts/aace-module-dependencies.py --assembled "$P/aac" --assembled "$P/auto-plain" --check` ×2 | PASS（退出 0；两次 stdout、完整图、摘要逐字节相同） | 内含示例 `aac 8.20s`、`auto-plain 5.62s` | 内含 | n/a | n/a | `14.77s` / `14.86s` |
| `python3 scripts/test_aace_module_dependencies.py --prepare` | PASS（构建、装配、基线报告、`git archive` 导出副本） | `0.21s` 构建预检 | 报告 `14.878s`，导出 `2.268s` | n/a | n/a | 约 `17.5s` |
| `python3 scripts/test_aace_module_dependencies.py` | PASS（`22/22`，`0` 排除） | 复用上面的准备 | 含在用例内 | `38.467s` | 含在用例内 | `38.571s` |
| `cargo t ace-aac-frontend`（`fixed-tests.py ace-aac-frontend --prepare-only` 后 `--run-prepared`） | PASS（`98` 执行，`3` 既有 ignored 排除，`0` 失败，`0` 未跑；`gate_passed: true`，`source_state == prepared_source_state == 6f4dc1ac…`） | `1.06s`（前一次 `47.83s`，随后因脚本改动重新准备） | 未单独观测 | `123.545s`（驱动自计；调用层 `123.509s`） | 含在内 | `123.81s` |

首败记录：`cargo t ace-aac-frontend` 直接运行退出 2（`PREPARATION_REQUIRED`）；`--run-prepared` 不带 `--out` 退出 2。两者均为驱动要求的调用形式，不是产品失败。占用检查：开建前 `lang-1430` 有 `cargo test` 在跑，待其结束后才构建；固定组启动前空闲（等待 `0s`）。

### 新增用例耗时（全部 ≤ 10.000s）

| New case ID | What behavior and oracle it tests | Profile | Actual elapsed seconds | Result / ≤10s gate |
|---|---|---|---:|---|
| `scripts/test_aace_module_dependencies.py::test_duplicate_and_unsupported_imports_are_reported` | 重名导入与未支持导入形式在绑定被拒时仍由文本扫描报出 | debug/test + 已构建示例 | 6.142s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_legal_entry_is_bound_and_adds_real_call_edges` | 合法入口经真实绑定通过，新增入口→semantic_tree、入口→profile_identity 的实际调用边 | debug/test + 已构建示例 | 5.839s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_imports_inside_comments_and_strings_make_no_edge` | 入口里注释与字符串中的伪导入：绑定通过、无导入、输出无 ghost | debug/test + 已构建示例 | 5.838s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_missing_import_is_a_graph_check_rejection` | 入口 `use app.absent_mod.nothing`：`binder.rejected`（`source.module-missing`）与 `import.missing`，退出 1 | debug/test + 已构建示例 | 5.621s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_removing_only_the_rule_lets_the_counterexample_pass` | 只去掉 L01 时该可解析反例通过；去掉 L02 仍失败 | debug/test + 已构建示例 | 2.311s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_relocated_root_keeps_repository_relative_paths` | 专树与导出副本的 cargo 图逐项相等，路径均为仓内相对 | debug/test + 已构建示例 | 2.238s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_tree_and_metadata_agree_for_the_cte_root` | `cargo tree -p ace-source-cte -e normal` 的 40 条仓内边与 metadata 解析边完全相等 | debug/test + 已构建示例 | 1.216s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_resolvable_cte_to_native_reports_start_end_and_path` | dev 类 cte→native：L02 同上 | debug/test + 已构建示例 | 1.202s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_test_only_edges_are_not_product_dependencies` | `ace-av` 的 `a2x-*`、`ace-native` 只在 dev 类可达，不进 normal 闭包；中立门面无 test-only | debug/test + 已构建示例 | 1.141s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_baseline_copy_passes` | 导出副本上无违规无缺口，各根三类计数与专树一致 | debug/test + 已构建示例 | 1.139s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_resolvable_cte_to_av_reports_start_end_and_path` | dev 类 cte→av：L01 报起点、终点、`[dev]` 路径与出处 | debug/test + 已构建示例 | 1.136s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_resolvable_facade_to_implementation_reports_start_end_and_path` | dev 类 门面→实现：L04 同上 | debug/test + 已构建示例 | 1.133s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_resolvable_query_to_cte_reports_start_end_and_path` | dev 类 query→cte：L03 报两条（cte 及经它的 lowering） | debug/test + 已构建示例 | 1.128s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_reverse_edges_the_resolver_rejects_keep_the_original_error` | 插入 cte→av、门面→实现、query→cte 及经中间包 cte→native：原样保留 cargo 的 `cyclic package dependency`，退出 1，不出 VIOLATION | debug/test + 已构建示例 | 0.848s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_stale_report_is_a_graph_check_rejection_and_recovers` | 报告后改动磁盘文件：`closure.stale` 退出 1；还原后同一报告通过 | debug/test + 已构建示例 | 0.620s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_real_closure_scan_equals_binder_imports` | 两套真实装配的九模块：文本扫描导入与真实 AV 绑定导入逐条相等（每套 230 内部 + 2 外部） | debug/test + 已构建示例 | 0.230s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_stale_call_site_fails_then_recovers` | 清单符号改名：`callsite.stale` 退出 1；还原后通过 | debug/test + 已构建示例 | 0.191s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_swapped_same_name_module_is_an_assembly_rejection` | 同名异配置内容交换与错配置标签均为装配拒绝，不是图检查拒绝 | debug/test + 已构建示例 | 0.182s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_the_guide_list_passes_against_this_source_tree` | 指南 36 条调用点逐条对源码核对通过 | debug/test + 已构建示例 | 0.156s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_deleted_module_is_an_assembly_rejection` | 删除被引用模块：`assembly.rejected`（`missing [semantic_tree.at]`），不进绑定 | debug/test + 已构建示例 | 0.152s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_scan_ignores_comment_and_string_text` | 行注释、块注释和字符串（含转义引号）里的 `use app.ghost.*` 不产生导入，只识别真实导入及其行号 | debug/test + 已构建示例 | 0.001s | PASS ≤10s |
| `scripts/test_aace_module_dependencies.py::test_scan_reports_unsupported_duplicate_and_missing` | 符号列表形与 `super.x` 记为未支持，同名绑定记重名，目标不在闭包记缺项 | debug/test + 已构建示例 | 0.000s | PASS ≤10s |

- **计划 §6 固定组的偏差**：`cargo t` 直接调用被固定测试驱动拒绝，改为其要求的 `--prepare-only` 与 `--run-prepared <manifest> --out <dir>` 两步。`case-ace-source-query-934`、`case-ace-source-cte-936` 未运行：本计划未触及查询或执行实现。
- **另一处偏差**（复审 F-03）：§6 的 `cargo run … -- aac "$P/aac"` 实际按测试纪律拆为显式 `cargo build` 后运行 `target/debug/prepare-m4-profile`，输出等价（`source=fixture`）。
- **待复审**：AC-01、AC-02、AC-03。待 merge：AC-04、SD-01 发布、路线回填、M8.5 适用项。V-01 的“换根目录”由专树与导出副本对比覆盖。

2026-12-24 · stage: review · PLAN-1441 r2 · outcome: pass（F-01 随后修复并做受影响复审）· next: merge / T-05。独立复审子代理在独立上下文重备输入并实测，`reviewed_commit` 起初为 `9adad639f`，见[复审](../../reviews/plan-1441.md)。F-01（文字级）：L02 引用的白名单同时禁止 `ace-comptime*` 探针包，规则只匹配 `ace-native`。按出处补全规则而非缩短引用：`804eebe961` 给 L02 加 `ace-comptime` 前缀并新增用例，同步指南与 SD-01 的 L02 行；`bab6272f7` 写定该用例的四个终点（首跑 `4 != 1`，命令行为正确、期望写错）。`bab6272f7a` 上 23 例通过，最慢 `6.002s`；两次生成 stdout 与完整图逐字节相同，与修复前摘要一致。F-02、F-03 为备注，已在上面更正。

2026-12-24 · stage: merge · PLAN-1441 r2 · outcome: pass · delivery commit `eef278494609441ee02ae82922d3e56af8805be9` fast-forward 到 `aace-dev`。`aace-dev` 在复审期间两次前进（1430 落地到 `5747df5bf2`，1442～1444 落地到 `3833e43316`），两次变基后 `git range-diff` 逐条等价；与 1443 在 `aac-service-boundary.md` 末尾的小节并存（1443 在前），本计划小节逐字节未变。同一评审者三次重绑，结论均为 pass，见[复审](../../reviews/plan-1441.md)。

- **变基带来的两处**：1430 把重开测试迁到原生执行，命令自己报出 `callsite.stale`，调用点改为 `generated_profiles.rs` 的 `m4_native::run_native(tag, files)` 并补 `frontend.rs` 的 AV 车道行（清单 37 条）。新基线上 `ace-aac-frontend` 的 12 例 `m4::checked_events::*` 需要 1430 的 Gen1 编译入口（`AAC1053_GEN1_DIR`），缺它时在新基线首次重跑为 99 通过 / 12 失败；按 1430 留存日志的配方在本树重建入口后通过。
- **冻结复验**（`eef2784946`，Spark Linux ARM64）：示例构建 `5.32s` 零告警；Gen1 入口重建 `85.20s`（runtime-dev 档）；`test_aace_module_dependencies.py` `23/23`，`41.334s`，最慢 `6.202s`；命令两次生成 stdout 与完整图逐字节相同；固定组 `ace-aac-frontend`（`--prepare-only` 后 `--run-prepared`）`118` 执行 / `3` 既有 ignored 排除 / `0` 失败，`gate_passed: true`，`source_state == prepared_source_state`，驱动墙钟 `168.086s`（等待其他代理的组两次，共约 1 分钟）。评审者自带 Gen1 目录重跑同组：`118` / `3` / `0`，并做了不带该目录时恰有 12 例具名失败敏感性负控。
- **AC-04**：冻结复验通过；SD-01 随交付落在 `aace-dev`；路线回填见 [M5 路线](../../design/strategy/v06-m5-delivery-roadmap.md#spark)；M8.5 适用项与未验范围见[报告](../../reports/plan-1441.md)。

2026-12-24 · stage: cleaned · PLAN-1441 r2 · outcome: pass。专树 `~/.codex/worktrees/lang-1441/auto-lang`（干净、零符号链接，落地提交 `eef2784946` 在 `aace-dev` 上核过为祖先）、分支 `plan-1441-dev` 与空组目录已删除。路径对账：本计划用到的输出目录只有 `~/autostack/plan-artifacts/plan-1441`（含评审者的 `review/`、导出副本、两份 Gen1 预制、各组收据，`94,558` 项 / `2,677,860,709` B / `0` 符号链接 / `1.45s`）和 `/tmp/1441-root.toml.bak`，均已删除；`.retention/policy.json` 已记为 deleted，无具名保留。摘要已折叠进本计划、[复审](../../reviews/plan-1441.md)与[报告](../../reports/plan-1441.md)。另在 `KNOWN-DEBT-AND-RISKS.md` 登记 Gen1 预制配方未成文一项，交 PLAN-1430 负责人。

## 10. 待澄清事项

若动态注册不能从当前源码或实跑追溯，由语言仓模块负责人标记调用点待判，补实际调用证据后方可标可移除。历史违规需独立归属，不能静默扩大允许清单。
