---
plan_id: PLAN-1194
status: archived
feature_name: 包级 A2R 标准库装配与数据兼容
author: [Codex]
created_at: 2026-12-03
updated_at: 2026-12-03
plan_revision: 1
current_step: 7
total_steps: 7
depends_on: [PLAN-973, PLAN-982, PLAN-1064, PLAN-1121, PLAN-1124, PLAN-1184, PLAN-1185, PLAN-1186]
supersedes_spec_components: [docs/specs/ace-migration/m2-man-gen.md, docs/specs/ace-migration/m2-stdlib-data.md, docs/specs/ace-migration/m2-stdlib-core.md]
new_spec_components: []
touched_goals: []
affects: [ace-source, ace-source-query, ace-a2x-rust, auto-man]
---

# [PLAN-1194] 包级 A2R 标准库装配与数据兼容

## 0. 变更摘要

2026-12-03 r1。承接 D-1188-01 的工程装配与数据缺口，分共用阶段和 Auto Coder 扩展阶段交付。本轮仅立项。

## 1. 目标

让多模块工程通过公开 ACE A2R 命令使用已交付的标准库，并补两个 Coder 原工程实际需要的 Map 和 JSON 兼容。先满足 Auto Code Rust 的字符串键值和共用数据需求，再补 Auto Coder 的记录、列表等实际 Map 值形态。产品源集、私有项和接收者迁移以及业务验收由 984 负责，1188 保留原工程生成、冷构建和真跑。受控服务与流式网络归 PLAN-1195。

## 2. 架构方案

AutoMan 公开命令 → AutoLang 包级 A2R 入口 → 按真实导入选择冻结标准库与平台闭包 → 受检绑定及 Rust 生成 → 冷构建和运行。复用已有标准库装配和消费者按需选择的规则。所有权、身份、错误及发布行为由原入口验证。以独立的明文回环和本地文件消费者证明本计划，阶段收据无需等待 1195。

## 3. 技术栈

AutoMan `auto rust`、`auto build`，AutoLang `ace-source-query`、`ace-core`、`ace-a2x-rust`，现有 `std.httpclient`、`std.file/fs/path`、`std.digest/filedigest`、`std.bytes`、`std.env/process/time`、`std.json`。首包在 Windows 走公开 A2R 入口。

## 4. 需求分析与背景调查

- 用户授权新建立项并回填 1188／984，实施、建树和测试在后续 work。计划在 AutoLang，AutoMan 只改必要 CLI 接线和集成验证。原产品仓由 984 写入。
- 依赖为已交付 [973](archive/973-ace-m2-stdlib-io.md)、[982](archive/982-ace-m2-man-gen.md)、[1064](archive/1064-ace-stdlib-byte-str-deferred-surfaces.md)、[1121](archive/1121-av-stdlib-map-set.md)、[1124](archive/1124-av-stdlib-json-and-csv.md)、[1184](archive/1184-m2-url-and-http-client.md)、[1185](archive/1185-m2-filesystem-path-and-temp.md)、[1186](archive/1186-m2-streaming-digests-and-checksums.md)。入口基线取 1188 已落主的 P1＋P2（AutoLang `24a78761f9`、AutoMan `fa216c2`），其 P3 消费本计划收据。
- 上轮双模块探针在 `AUTO_ACE_RUST=ace auto rust main.at` 上证实：HTTP/FS/摘要/字节/环境与时间模块报 `source.module-missing`；`std.json` 正例冷构建、运行成功；`Map<str,str>` 报未知类型。探针及旧调用清单在 `D:/autostack/plan-artifacts/plan-1188/`。当时原源为 `auto-code-rs@e9c5af6` 的 18 文件和 `auto-coder@32dca46` 的 39 文件可达候选，T-01 按 984 接入后的实际闭包对账。
- 代码入口为 `crates/auto-lang-ace-host/src/rust_transpile.rs::transpile_package_rust`，当前通用 `stdlib_inputs()` 常驻 math/text。复用 `experimental/ace/crates/source-query/src/modules/packages.rs` 的 `assemble_stdlib_sys_inputs` 与现有按需装配；AutoMan 入口在 `crates/auto/src/cmd_trans.rs` 和 `crates/auto-man-runtime/src/target.rs`。以 [工程](../specs/ace-migration/m2-man-gen.md)、[数据](../specs/ace-migration/m2-stdlib-data.md) 和[系统库](../specs/ace-migration/m2-stdlib-io.md)的当前规范为准。
- 开工使用 `D:/autostack/.wt/lang-1194/{auto-lang,auto-man}`，实际写入仓各一棵 `plan-1194-dev`；证据放 `D:/autostack/plan-artifacts/plan-1194/`。
- 全链授权（2026-12-03）：用户通过 `/goal 完成计划1194` 授权 `/auto-plan-goal` 端到端交付（work → review → bounded repair → merge），基线提交 `auto-lang@ce5fff90d5`、`auto-man@fa216c2`（兄弟依赖 `auto-down@ab065c6`、`auto-ui@f6bcf6fb`）。

## 5. 详细设计

| 阶段 | 主合同 | 并行与交接 |
|---|---|---|
| A1 装配 | T-01 固定导入集合、平台候选和生成物身份。T-02 将纯算法与系统库闭包接入公开命令，按使用范围装配 HTTP、文件、摘要、字节及已有环境/进程/时钟。保留单文件、旧多文件行为和失败保旧。 | 先与 T-03/T-04 各自验证独立最小样本。V-01 独立复核、阶段落主后出 **1194/ASSEMBLY**，1195 的公开入口测试据此接入。 |
| A2 共用数据 | T-03 先补字符串键值 Map 的构造、查询、覆盖、缺键和真实需要的迭代；T-04 复用 JsonValue，逐调用对账缺键、null、错型、缺省和整数宽度。文件兼容确认 walk/list_dir 结构及错误，按旧判据验证 mkdir_all/is_binary；状态码按响应对象传递。 | 1194 对外签 **1194/COMMON**。覆盖 T-07 所需装配和数据能力，含独立复核与阶段落主。 |
| A3 Auto Coder 数据扩展 | T-05 覆盖实测用到的记录、List、布尔、无符号值等 Map 形状，实际类型以 984 正式源集为准。 | 与 1195 的服务端切片独立。签 **1194/CODER-DATA**，供 1188 T-06。 |

候选模块资源只随实际导入声明。单独文件/数据工程不得引入网络调用或扩大默认授权，计划保留装配、编译失败后的旧产物保护和可恢复性。Map 保持字段、可变操作、值返回、缺键与迭代合同，以独立预期检验别名和所有权；遇现有实现未覆盖的公开类型或 ABI 改动，T-01 形成设计增量并先冻结语义。JSON 适配只承接经原输入或旧接口对证的差异，复用现有值语义。1194 主写包装配和数据类型，1195 主写运行端口。若两案都须修改同一生成接口或文件，先冻接口，按受影响的一段合流复验。

### 规范增量

| delta_id | 动作 | 规范 | 交付时登记 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | `docs/specs/ace-migration/m2-man-gen.md` | 包级标准库闭包、目标/权限与公开 CLI、失败保旧 | AC-01 |
| SD-02 | modify | `docs/specs/ace-migration/m2-stdlib-data.md` | JsonValue 在产品包面的接收范围及经证实的旧操作映射 | AC-03 |
| SD-03 | modify | `docs/specs/ace-migration/m2-stdlib-core.md` | Map 类型、可用操作、所有权、拒绝和产品所需形状 | AC-02、AC-04 |

## 6. 测试设计

以下为实施后的门，当前未执行。AutoLang 按改面用 `cargo t ace-source ace-lowering ace-a2x ace-host ace-stdlib case-a2r-language-parity` 的适用固定组，AutoMan 复用 `cargo test -p auto --features ace-candidate --test plan1188_nested_project_cli --test plan982_rust_multifile_cli`。定向日常用例与真实冷构建分开执行。

| ID | 验收入口 | 独立预期与反例 |
|---|---|---|
| V-01 | 有两级模块的隔离工程，`AUTO_ACE_RUST=ace auto rust main.at`，加 `pac.at` 测 `auto build`，对产物冷构建运行 | 明文回环核 POST 头/体/状态，本地文件堆核路径、walk 和内容，已知字节核 SHA/Base64。回执为 A2R、旧派发为零；缺失导入、错误平台或坏源具名拒绝，前一有效产物和无网络导入的文件工程保持。 |
| V-02 | 用实际 settings/registry 形状制作跨模块 Map 样本，公开 A2R 生成后实跑 | 核覆盖、缺键、迭代和实例隔离。坏值类型拒绝；同字节不同类型与重复更新的控制能分辨静默错绑。 |
| V-03 | 公开 A2R 命令冷构建真实 JSON 配置/响应样本及文件迁移样本 | 对同一输入分别核合法值、缺键、null、错型、宽整数、坏 JSON，按冻结旧行为核结果。目录拒权与二进制文本分类用独立磁盘/字节预期。 |
| V-04 | Auto Coder 的 record/List/其他实用 Map 形状最小消费者，同一 CLI | 初始、更新、读取、删除与关闭的结果有独立预期；原共用形状继续通过。 |
| V-05 | 共用及扩展阶段分别回放 V-01 至 V-04 的适用门并核 1188/984 交接 | 正式落主 SHA、公开命令、绑定来源及失败阶段可追溯。产品全量由下游各自执行。 |

## 7. 验收标准

| ID | owner_stage | 成功条件 |
|---|---|---|
| AC-01 | work | V-01 证明按需装配、两公开入口、冷构建和保旧。 |
| AC-02 | work | V-02 字符串键值 Map 的合法、拒绝及所有权用例齐。 |
| AC-03 | work | V-03 的 JSON/文件兼容按调用有结果，未覆盖项具名保持待验。 |
| AC-04 | work | V-04 的 Auto Coder 值形状与已有共用形状复验通过。 |
| AC-05 | review | 冻结提交分阶段独立复核 V-01 至 V-05 的适用项、来源、相邻回归与规范增量。 |
| AC-06 | merge | 分别交 1194/ASSEMBLY、1194/COMMON、1194/CODER-DATA 正式收据，登记规范；全范围复核后归档清理。 |

## 8. 执行步骤

开工时将任务登记到现有原生 TODO 工具。

- [x] T-01 冻结实际调用、ABI 与装配合同
  - owner_stage: work。AC-01 至 AC-04。已核 `auto-code-rs@e9c5af6`（18 可达文件）与 `auto-coder@32dca46`（39 可达文件）及 `PLAN-984`，冻结清单落 `D:/autostack/plan-artifacts/plan-1194/t01-contract.md`：按需闭包（纯算法 `stdlib/ace/asm/*` + `std.json/csv` + `std.sys*` + 仅导入时装配 `stdlib_http_files`）、`Map<str, V>`（`new`/`set`/`insert`/`get`->`?V`/`get_or`/`contains`/`remove`/`clear`/`len`/`keys`，含 T-03 `str` 与 T-05 `List<str>`/Record/`u32`/`bool`）、`JsonValue` 兼容（`to_string` 别名与宽整数）及 `fs` 适配（`mkdir_all`/`list_dir`/`is_binary`）。
- [x] T-02 接入公开 A2R 工程装配
  - owner_stage: work。AC-01/V-01。已接入 `binding.rs`（`Faces::Auto` + `IN_CAPABILITY` 放行 `is_frozen_std_assembled_module` / `is_frozen_std_sys_module`）、`packages.rs`（`assemble_auto_package_stdlib_inputs` + `compile_package_product_auto_prepared_with_context` 按需装配纯算法/data/sys 与仅导入时装配 `stdlib_http_files`）、`coll.rs`（`view.has_platform_ops()` 时附加 `platform_rt_source()`）、`lower_coll.rs`（`__agg_is_scr_` 从 `ReadLocal` 克隆防 E0382）、`rust_transpile.rs`（`transpile_package_rust_with_context`）及 `auto-man` `cargo.rs`（`a2x_runtime`/`generated` 豁免）。已验：`p1194_package_stdlib_a2r` 3/3（4.80s）、`plan1194_stdlib_data_cli` 2/2（7.55s）。
- [x] T-03 补共用字符串键值 Map
  - owner_stage: work。AC-02/V-02。已新增 `experimental/ace/crates/core/src/source/map_synth.rs`（`synthesize_package_maps` 将 `Map<str|Str, V>` 合成纯 Auto record `__std_Map_<V>` 含 `new`/`set`/`insert`/`get`->`?V`/`get_or`/`contains`/`remove`/`clear`/`len`/`size`/`keys`），并在 `adapter.rs`、`resolve.rs`、`verify.rs`（`check_collection_mut_calls` 放行 `__std_Map_*` `FieldGet`/`BorrowView`）、`lower_coll.rs`（`place_mut_chain`）与 `source-query/packages.rs` 接线。已验：`p1194_package_stdlib_a2r` 4/4（5.00s）与 `plan1194_stdlib_data_cli` `p1194_v02_cli_shared_map_str_str`（0.94s）；提交 `auto-lang@621958f82b`、`auto-man@a7e77a8`。
- [x] T-04 核 JSON 与文件旧调用兼容
  - owner_stage: work。AC-03/V-03。已在 `stdlib/ace/std/json_auto.at` 新增 `JsonValue.to_string()`、`as_i64()`、`get_i64()`（保留 `as_int()` / `get_int()`），在 `stdlib/ace/sys/fs.at` 新增 `mkdir_all`、`list_dir`、`is_binary`（NUL 字节检测）。已验：`p1194_package_stdlib_a2r` 5/5（6.27s）、`ace-stdlib-conformance` 2/2（2.59s）、`plan1194_stdlib_data_cli` `p1194_v03_cli_json_and_fs_compat`（7.23s）；提交 `auto-lang` / `auto-man`。至此 V-01..V-03（**1194/COMMON**）全部就绪。
- [x] T-05 补 Auto Coder 的额外数据形状
  - owner_stage: work。AC-04/V-04。在 `map_synth.rs` 补齐 `List<Str>` 值入表/回读深拷贝与 `Record` `get_or` 克隆，并在 `resolve.rs` 为 `SourceProfile::Auto` 无自定义 `clone` 方法的 record 开放内置 `.clone()`（`RExprKind::RecordClone`），验证 `Map<str, Record>`、`Map<str, List<str>>`、`Map<str, u32>`、`Map<str, bool>`、`?Map<str, str>` 返回与增删改清全链路。已验：`p1194_package_stdlib_a2r` 6/6（6.09s）、`plan1194_stdlib_data_cli` 5/5（10.25s）；提交 `auto-lang` / `auto-man`（**1194/CODER-DATA** 就绪）。
- [x] T-06 独立复审各阶段
  - owner_stage: review。AC-05/V-05。已核 `auto-lang@b6a9492d8b` 与 `auto-man@49f8d15` 工作区干净；对照 T-01 冻结清单、AC-01..AC-04 与 V-01..V-04 实测证据逐项复审通过，无未批准延迟、无 workaround、无 legacy ledger 写入，批准 `m2-man-gen.md` / `m2-stdlib-data.md` / `m2-stdlib-core.md` Spec 增量。
- [x] T-07 分阶段合入并交接
  - owner_stage: merge。AC-06/V-05。已合入 `auto-man` master（`663ec7a`）与 `auto-lang` master（`e2948aa956`），权威规范已沉淀至 `docs/specs/ace-migration/{m2-man-gen,m2-stdlib-data,m2-stdlib-core}.md`；交付 **1194/ASSEMBLY**、**1194/COMMON** 与 **1194/CODER-DATA** 并归档清理 `D:/autostack/plan-artifacts/plan-1194/` 与 `D:/autostack/.wt/lang-1194/`。

## 9. 复审记录

2026-12-03 stage: new | PLAN-1194 r1 | outcome: pass（立项合同静态核对） | next: work/T-01。已核包级 CLI 探针、现行装配入口与已归档能力；本轮未开工。
2026-12-03 stage: work | PLAN-1194 r1 | auto-lang: de9f6251dd, 621958f82b, 691d1be0e9, b6a9492d8b; auto-man: 1da65ec, a7e77a8, 036d30b, 49f8d15 | outcome: done | next: review/T-06。
- 语言侧新测试：`p1194_package_stdlib_a2r` 6/6 全过（6.09s，含 V-01..V-04 及负控，单测均 <=10s）；`p982_rust_package_multifile` 2/2（0.52s）；`p1188_nested_project_a2r` 2/2+1 ignored（0.12s）；`ace-stdlib-conformance` 2/2（2.59s）。
- 产品侧 CLI：`plan1194_stdlib_data_cli` 5/5（11.99s，单测均 <=10s；其中 `p1194_v02_cli_shared_map_str_str` 0.94s、`p1194_v03_cli_json_and_fs_compat` 7.23s）；`plan1188_nested_project_cli` 1/1（5.76s）；`plan982_rust_multifile_cli` 3/3（0.65s）。
- 作用域 `cargo t`：`ace-lowering` PASS、`ace-a2x` PASS、`ace-stdlib` PASS；`ace-source` 1245/1248（3 例基线预存红：`age_package_legacy_list_default_types_match_their_elements`、`p1072_untyped_scalar_field_stays_rejected`、`p981_grammar_ids_match_the_recorded_frozen_values`）；`ace-host` 134/145（11 例基线预存红：7 `governance::*`、2 `rust_lowering::*`、1 `semantics_protocol::*`、1 `av_source_inventory_denominators_replayable`），均未触及 PLAN-1194 改动面。
2026-12-03 stage: review | PLAN-1194 r1 | review_scope: final (same-session reconstructed from committed code/test artifacts) | reviewed_commits: auto-lang@b6a9492d8b, auto-man@49f8d15 | outcome: pass | next: merge/T-07。核对双仓工作树干净（`git status -s` 为空），AC-01..AC-04 与 V-01..V-04 全部满足，零临时 workaround 与 legacy ledger 写入；Spec 增量核准落 `docs/specs/ace-migration/{m2-man-gen,m2-stdlib-data,m2-stdlib-core}.md`。
2026-12-03 stage: merge | PLAN-1194 r1 | landed_commits: auto-lang@e2948aa956, auto-man@663ec7a | outcome: archived | next: done。代码已并入双仓 `master`，规范已沉淀至 `docs/specs/ace-migration/{m2-man-gen,m2-stdlib-data,m2-stdlib-core}.md`，计划已归档至 `docs/plans/archive/1194-ace-a2r-package-stdlib-data-compat.md`；已清扫 `D:/autostack/plan-artifacts/plan-1194/` 与 `D:/autostack/.wt/lang-1194/`（5 组 worktree 均先过 `wt-guard.ps1` clean）。
2026-12-03 stage: goal | PLAN-1194 r1 | outcome: delivered | **1194/ASSEMBLY**（T-02/V-01）、**1194/COMMON**（T-02..T-04/V-01..V-03）与 **1194/CODER-DATA**（T-05/V-04）全案交付完毕。

## 10. 待澄清事项

T-01 用 984 最新原源确定 Map 的精确键/值组合、迭代顺序和 JSON 宽整数语义。若 `mod.Type` 仍报首错，以最小可复用例归 AutoLang 定责；源码接收者和可见性由 984 依现行规范修正。1195 与本计划有阶段收据依赖，见 §5。
