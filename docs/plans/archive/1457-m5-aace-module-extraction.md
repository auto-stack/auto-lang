---
plan_id: PLAN-1457
status: archived
feature_name: "M5 · AACE 装配模块独立拆分"
author: [Codex]
created_at: 2026-12-25
updated_at: 2026-12-25
plan_revision: 1
priority: P0
depends_on: [PLAN-1438, PLAN-1441, PLAN-1451, PLAN-1452]
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1457] M5 · AACE 装配模块独立拆分

## 0. 变更摘要

**P0 · 已归档 6/6（受审迁移提交 `N=7d2458f2ae`，独立终审 `52f055be14` PASS）。** 已将 `profile_identity` 拆入纯 `std` 独立单元并合入 `master`，完整保留 1455 EOF 守卫与 1451 重锁 233 条导入，完成与 1464/1458/1459/1452 交点复验、冻结固定组并集与 SD-01 规范沉淀，并完成守卫清理。

## 1. 目标

让配置身份的生产、装配和读取可独立验证。以真实 Auto 驱动证明拆分后仍取到正确版本，依赖不得逆向指回语义层或宿主。

## 2. 架构方案

先把 `profile_identity` 的生产从装配器拆入独立单元，提供最小输入与显式输出。保留 Rust 调用门面及生成模块名。用入口实际读取证明结果，不能只搬文件或换名字。

## 3. 技术栈

Spark Linux ARM64，Auto、Rust、AV 装配、Cargo 依赖和 1441 的 Python 检查器。M4～M8 不安排 Windows 或 Aunix 验收。产品默认保持 RACE，正式替换归 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。

## 4. 需求分析与背景调查

[Design 78](../design/78-v06-aace-and-product-architecture.md#m5-second) · [M5 第二批](../design/strategy/v06-m5-delivery-roadmap.md#second) · [规范总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-service-boundary.md)

[1441](../reports/plan-1441.md) 的九模块分析显示 `profile_identity` 在闭包内无调用者，驱动仍用 `app.profile_identity.*`。`tests/aac-syntax/src/m4_profiles.rs` 同时有 `profile_identity_source`、`custom_identity_source` 与装配、重开逻辑。[1452](../reports/plan-1452.md) 的 `src/m4_generated_replay.rs` 是真实消费者。基于 [1451](../reports/plan-1451.md) 的新锁，不能按首批旧包推断。

核 `80670887db` 上的真实目录和 `docs/guides/aace-module-dependencies.md`。仅写入下列装配身份和依赖验证面。1458、1459 使用原公开接口，不读取本案未交版本。

## 5. 详细设计

1. 独占 `tests/aac-syntax/src/m4_profiles.rs` 的身份构造段、新增 `src/m4_profiles/profile_identity.rs`（相对该包）、`examples/m5-module-inputs.rs` 和 `scripts/test_aace_module_dependencies.py` 的对应检查。`scripts/aace-module-dependencies.py` 只改本案必需的依赖规则。不得重写 SDK、会话或共享测试注册。
2. 拆出配置、GrammarId、来源和映射摘要、编解码版本、模块顺序等必要事实，清楚标出读取方及错误归属。独立编译或装配该单元，真实调用不能依赖整套查询、宿主和语义服务。原门面委托新单元，禁止并存两份判据。
3. 对固定档和定制档分别保存输入、输出及物理依赖图。保持现有文件数、路径、生成字节、公开符号、校验与拒绝顺序。未核身份不可发布。若发现必须改锁或 ABI，暂停该部分并交单独设计。`semantic_tree → semantic_frontend` 仅交下一步候选边界。
4. 用独立源文件扫描与 AV 绑定结果交叉验依赖。新增反向边需给路径，漏文件、错来源和未知调用者按缺口处理。记录遗留 Rust 调用的必要性和替代条件。

**并行与迁移。** [1454](archive/1454-m4-aace-joint-signoff.md) 已签收，[1455](archive/1455-m4-aace-mainline-integration.md) 已生效，[1458](archive/1458-m5-aace-project-session.md)、[1459](archive/1459-m5-aace-offline-sdk-upgrade.md) 已合回。按[交接规程](../design/strategy/v06-m5-delivery-roadmap.md#migrate)合入最新已验主线。重点核两侧均有修改的 `tests/aac-syntax/tests/m4/generated_profiles.rs`，保留 1455 的 `config-document` EOF 守卫。若合流撤销，保留专树并暂停迁移，禁止向 `aace-dev` 写入。

**交付记录。** 复审通过后按 SD-01 更新对应小节，保留其他案的规范。回填 Design 78、M5 第二批、复审及报告，注明实际调用、未验与恢复路径。不改派生索引。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-service-boundary.md` · 装配身份生产与依赖方向 | 身份生产与装配混合 → 最小身份单元可独立装配，原接口和输出保持 | 可验证真实入口依赖 | AC-01、AC-02、AC-03 |

## 6. 测试设计

T-01～03 的本树结果见 §9，T-04 迁移后须重跑 V-01～04。按本案真实提交准备独立依赖、工具与输出根。以下给出入口和判据，原样本、预算和平台条件保留。空集、跳过及工具准备失败单列。

| 用例 | 操作、输入与独立判据 | 验收 |
|---|---|---|
| V-01 | 按 1441 指南运行 `cargo build --offline --locked -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-module-inputs`。拆前后分别用 `target/debug/prepare-m4-profile aac "$P/aac"` 及 `target/debug/prepare-m4-profile auto-plain "$P/auto-plain"` 装配到各自空目录。核八配置身份和定制角色，逐文件比较。 | AC-01 |
| V-02 | 以最小驱动只导入身份模块，运行 AV 并与外部清单逐字段核对。再让 1452 的真实驱动消费，核普通函数、错配置和旧包拒绝。移除生产单元须失败，防止仍走旧内嵌路径。 | AC-02 |
| V-03 | 执行 `python3 scripts/test_aace_module_dependencies.py`，向隔离夹具注入普通、构建、开发和间接反向边，报告起止点和路径。改身份、缺模块、换序均不得进入发布目录。 | AC-02 |
| V-04 | 在两个新根重复 `python3 scripts/aace-module-dependencies.py --assembled "$P/aac" --assembled "$P/auto-plain" --check`，依赖图一致、无未知边。回到旧入口可读取原闭包，错误尝试后仍可重开良品。 | AC-03 |

按 1449 独立制备并设置 `AAC1053_GEN1_DIR`。运行 `cargo t ace-aac-frontend ace-aac-incremental`，加 1441 依赖验证、1451 重开和 1452 真实驱动。触及共享执行器才增补对应完整组。 work、review 定向验证，merge 在最终受审提交核受影响固定组并集与必要消费者。按 `covered_commit` 对账到期批次，`cargo t all` 仅按仓规在 Spark 主检出单实例运行。

## 7. 验收标准

- AC-01 · work · 拆出单元可独立构建并由真实入口调用，固定和定制模式均能定位来源。
- AC-02 · work · 拆前后身份等价，反向边与篡改均被独立检查拒绝，不改变既有包。
- AC-03 · work · 在合流后主线复现依赖、兼容与失败保旧，交依赖图差额。
- AC-04 · review · 独立核对 AC-01～03、源码差额、契约、告警和未验项。重放最小驱动、一个真实消费者和反向边。记录受审提交，不能以自测摘要代替。
- AC-05 · merge · 主线最终提交的受影响并集通过，SD-01 与实际行为一致，已交独立复建与回退说明。无未解释的必验失败。

## 8. 执行步骤

已从 `80670887db` 建树。保留原专树与工作提交 W，现可执行 T-04。专树 `~/.codex/worktrees/lang-1457/auto-lang`，分支 `plan-1457-dev`。Spark 主检出仅做计划簿记、接收已审提交和规定批次。登记 `P=~/autostack/plan-artifacts/plan-1457`，材料和外置缓存只写本案目录。真实同级依赖不建链接。任务跟踪器和 §9 按任务号记录命令、提交、首败、复验、执行和排除数、耗时及证据摘要。

- [x] T-01 · work · 接 §4，按 1441 指南记录闭包、调用方与原始产物。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，在 `m4_profiles.rs` 及新子模块拆出并接通身份生产。 V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，在 `m5-module-inputs.rs` 和依赖测试补反例与重开。 V-03、04，AC-02、03。
- [x] T-04 · work · 接 T-03 和 1455 生效记录，在原树保留工作提交 W，合入含真实合流点 M 的最新 `master`，登记迁移前后提交及差额。核主线装配器、锁和驱动。对比 1451 原包与主线，按 [1464 交接](../reports/plan-1464.md)复验九模块装配、F/T、1441 依赖检查和 1458 会话、1459 SDK 消费者。重新执行 V-01～04，提交复审。 AC-01～03。
- [x] T-05 · review · 接 T-04，独立重放 §7 指定用例，复核 §5，写 `docs/reviews/plan-1457.md`（新增）。AC-04。
- [x] T-06 · merge · 接 T-05 通过，核最终主线差额和冻结并集，按 §5 合回 `master`、沉淀规范，写 `docs/reports/plan-1457.md`（新增），更新路线、归档、守卫清理本案专树和材料。AC-05。

## 9. 复审记录

2026-12-25 · stage: new · PLAN-1457 r1 · outcome: pass · next: work / T-01。用户已同意以 `master@42e84986f5` 的 M4 §§6～7、M5 §2 及本轮七案分工立案。Spark 取号 `ee43ccb635`。仅立案，未实施或运行 §6。

2026-12-25 · stage: work · PLAN-1457 r1 · outcome: partial（T-01～T-03 完成，T-04～T-06 待前置）· next: 等待 1455 生效后 T-04。
- **专树与提交**：`~/.codex/worktrees/lang-1457/auto-lang`，分支 `plan-1457-dev`，起点 `80670887db`（aace-dev，含 1451～1453），工作提交 W=`f08b63eefe`（基线后 11 个提交）。改动 7 个文件：`tests/aac-syntax/src/m4_profiles.rs`（门面化）、新增 `src/m4_profiles/profile_identity.rs`（659 行）、`examples/m5-module-inputs.rs`、`tests/m4/generated_profiles.rs`、`tests/m4/domain_rows.rs`、`scripts/aace-module-dependencies.py`、`scripts/test_aace_module_dependencies.py`。`Cargo.lock`（`bf2ed355…`）、`aac/**`、夹具、SDK、会话与共享测试注册均未改；专树无符号链接、`git diff --check` 干净、工作树 clean。未合入 `aace-dev`、1454 签收组合或 1455 候选。
- **实现摘要**：身份生产（`app.profile_identity` 模块文本与 `manifest.json`）移入 `m4_profiles::profile_identity`，只依赖 `std`；输入是一个受检的 `IdentityFacts`（配置、档、叠层、生成器、GrammarId、来源/映射/模块摘要、契约与编解码版本、形状），输出是 `source()` 与 `manifest_json()`；无效事实在渲染前以 `IdentityError`（字段名）拒绝。原 `m4_profiles.rs` 的 `profile_identity_source`、`custom_identity_source`、`manifest_json` 与常量全部保留并委托，不存第二份格式。公开符号只增不改（`pub mod profile_identity`、`locked_identity_source`、`custom_identity_source_checked`、`GENERATED_MODULE_COUNT`、`IDENTITY_MODULE_FILE`、`MANIFEST_FILE`）。`m5-module-inputs` 新增 `--identity`（严格重开后只绑定 `profile_identity` 与一个只导入它的读取器，在 AV 上执行并与 `manifest.json` 逐字段比对）和负控 `--identity-override`。检查器新增身份段：单元源码反向引用、门面重复判据、未登记 Rust 调用者、读取器报告与独立文本扫描交叉核对。
- **T-01 基线（V-01 拆前）**：`cargo build --offline --locked -j 8 -p ace-aac-syntax-conformance --features m4-generated-driver --bin prepare-m4-profile --example m5-module-inputs` PASS（冷建 32.13s）。`prepare-m4-profile` 装配八档到 `$P/before/`，另以临时测试导出六个定制档身份（`$P/before/custom/`）。检查器通过：每档 231 内部导入 + 2 外部注入、26 调用对，`profile_identity` 闭包内 0 调用者（`$P/t01-before-check.log`、`t01-before-graph.json`）。§10 的复核结论：固定档入口是 `publish_assembled_profile`/`assemble_profile_files`，定制档入口是 `assemble_custom_bundle`→`custom_identity_source`。拆前身份生产的仓内调用者只有装配器自身与 `generated_profiles.rs` 一处测试调用；`generator_relock.rs` 只调 `validate_custom_bundle`，不产身份。两档都只需已验事实，未发现额外依赖。W 上格式与告警复核：所涉 5 个 Rust 文件 `rustfmt --check` 干净，构建与测试构建中指向 `tests/aac-syntax` 的告警 0 条（`$P/t05-final-build.log`、`t05-final-testbuild.log`）。
- **T-02 拆分（V-01、V-02）**：
  - 拆后逐字节等同：八档 × 10 文件共 80 个文件与基线 SHA-256 全同（`$P/t02-after-sha256.txt` 对 `t02-before-sha256.txt`）；六个定制档身份逐字节相同。首败 1 例：定制档注释头末尾的句点在新单元里抄漏，比对抓出 1 字节差，修正后全同。
  - 独立构建：`rustc --edition 2021 --crate-type lib --emit=dep-info,metadata` 单独编译该单元 PASS、零告警，dep-info 只列自身文件；`rustc --test` 运行其 6 个单元测试 6/6。
  - 最小驱动：`m5-module-inputs --identity aac=… --identity auto-plain=…` 两档各读 25/25、`bad: []`；程序只含 `app::main` 与 `app::profile_identity`，身份模块导入 0、导出 25。AV 类型检查首败抓出读取器把 int 与字符串字面量比较（`source.type-mismatch`），改为按类型给期望后通过。负控 `--identity-override aac=<auto-plain 身份>` 报 13 个 `BAD` 字段并判读取不完整。
  - Rust 测试 7/7（`cargo test … --features m4-generated-driver,portable-frontend --test portable_frontend plan1457`，3.6s）：`plan1457_p01` 八档门面输出＝单元对同一事实的渲染、清单亦同（0.104s）；`p02` 输入乱序/逆序闭包不变（0.056s）；`p03` 固定档读取器在 AV 上 25/25（`aac`、`auto-plain`、`age-package`，0.122s）；`p04` 改身份重开被拒、错配置名被拒、恢复后重开（0.079s）；`p05` 不可盖戳事实被拒（0.016s）；`c01` 六个定制档身份 SHA-256 钉到拆前渲染（0.020s）；`c02` 定制档读取器在 AV 上 17/17（`cus-a`、`conf-a`，0.045s）。包内 `--lib` 单元测试 6/6。
- **T-03 反例与重开（V-03、V-04）**：
  - `python3 scripts/test_aace_module_dependencies.py --prepare` 后运行：**39 执行 / 39 通过 / 0 排除**，wall 103.5s（基线 23 例 + 新增 16 例）。新增用例逐例 wall：读取器全字段 0.468s；检查器通过 aac 读取 9.297s、auto-plain 6.781s；错身份读成坏字段 1.519s；改身份/缺模块/改名/多余条目均不发布 3.915s；篡改包不进入新输出目录 0.364s；读取器程序反向边报路径 6.258s；覆盖缺少目录被拒 0.135s；单元独立构建（读收据）0.248s；源树通过 1.765s；单元反向引用报路径 3.441s；注释/字符串内提及不算引用 0.941s；缺单元 0.169s；门面第二份判据 3.473s；未登记调用者为缺口 2.624s；移除单元使装配器构建失败（读收据）0.228s。全部 ≤10s。
  - 两项构建对照放在 `--prepare`（测试体不构建，按测试纪律）：收据 `identity_focused` 记录单元独立编译（退出 0、依赖仅自身、`6 passed`）、导出副本完整构建退出 0、**移除单元后 `cargo build … --bin prepare-m4-profile --example m5-module-inputs` 退出 101、`E0583 file not found for module profile_identity`**、恢复后退出 0。
  - V-04：两个新根 `$P/v04/root1`、`root2` 各装配 `aac`、`auto-plain`，与基线逐字节相同；`aace-module-dependencies.py --assembled ×2 --identity ×2 --check` 两根均 `pass`（各约 15s），`graph.json` 与摘要逐字节相同。依赖图差额：Cargo、装配、同名模块、调用点四部分与基线图完全相等，唯一新增是 `identity` 段。新入口读取基线原闭包（`$P/before/`，拆前二进制产出）两档均 `accepted`、25/25。
  - 反例（注入隔离副本后检查器均报路径，恢复后通过）：单元追加 `use ace_core::…`、`use super::…`、`include_str!`、`std::env` → `identity.unit.reverse-edge`（文件:行、指向的归属、源行），含放在单元测试模块之后的引用；门面追加 `auto_lit`、函数模板、注释头、清单 schema → `identity.facade.duplicate`；去掉 `mod profile_identity;` → `not-delegating`；未登记调用者 → `identity.caller.unknown`（缺口），登记调用者不再调用 → `identity.caller.stale`；读取器导入/调用语义模块、身份模块自身导入 → `identity.reverse-edge`（起止点与路径），文本扫描与绑定不一致单列；程序多出模块 → `program.shape`；少一行 `OK` → `reader.incomplete`。
- **固定组（`cargo t --timings`，`--prepare-only --debug-tools` 后 `--run-prepared`，`AAC1053_GEN1_DIR=$P/gen1/release`）**：`ace-aac-frontend` **155 执行 / 155 通过 / 3 既有 ignored 排除**，wall 29.4s；`ace-aac-incremental` **41 / 41 / 0**，wall 9.6s；准备 18.5s。首败记录：首次运行 `ace-aac-frontend` 149 通过 / 6 失败，6 例全是 `m4::consumer_replay` 的具名准备错误（`$P/generated-replay/generated-scalar` 等回放包不存在）；用真实 `m4-generated-replay` 为八档制备 32 个回放包（`generated-`、`handwritten-`、`native-generated-`、`native-handwritten-`，440s）后复跑全绿。Gen1 release 编译入口按 1449 制备（冷建 108s）。1452 真实驱动另做负控：回放包 `IDENTITY` 追加内容后 `v01_ordinary_generated_pipeline_executes_14…` 以 `bundle identity mismatch` 失败，恢复后 `m4::consumer_replay` 16/16。
- **沿途修正（均为本案写入面内）**：(1) 检查器原先跳过 `#[cfg(test)]` 之后的全部文本，放在单元测试模块之后的反向引用会漏检，改为只抹去花括号配平的测试模块块；(2) 检查器把新测试 `domain_rows.rs` 判为未登记调用者并使整轮转红，按设计把它登记为已核调用者（现有调用者 2 个）；(3) 1441 的导入计数断言 `2*232` 在本案起点已过期——1451 重锁（`7f1e5428d1`）给 `aace_gen_lexer.at` 加了一条导入，基线闭包实测 233，断言改为 `2*233` 并注明出处；(4) `--report` 模式遇身份违规曾 `KeyError`，打印改为按违规类型分路。
- **未验与范围外**：Windows、Aunix、x64 ELF（归 M8.5）；`cargo t all` 未触发（1457 非 10 的倍数，无具名里程碑）；其他固定组未跑（改动只在 `tests/aac-syntax` 与两份脚本）。示例里的最小读取器只走固定档；定制档由 Rust 测试 `c02` 在 AV 上读取（17 个函数，`overlay_list` 以横幅叠层为期望）。把 auto-plain 回放包冒充 `generated-aac` 的对照是空对照——`consumer_replay` 16 例不消费 `aac` 包；错配置拒绝的实际证据是 `plan1457_p04` 的重开路径与 1441 既有的错标用例。`semantic_tree → semantic_frontend` 未动，仍是下一步候选边界。
- **交复审/合入时处理**：(a) `docs/guides/aace-module-dependencies.md` 不在本案写入清单内，尚未补 `--identity` 与身份段说明，拟随 SD-01 在 T-06 更新；(b) 主检出 `.githooks/pre-commit` 在中文 locale 下把 `wc` 的「总计」行计为文件（报 `仅测到 6/5 个暂存文件`，必现而非瞬时），本案提交以 `LC_ALL=C` 使其正确测量，未绕过门禁；建议另行修复；(c) 仓内 `cargo fmt -p` 会改动大量无关文件，本案只保留所涉文件的格式化并回退无关改动，所涉 5 个 Rust 文件 `rustfmt --check` 干净、无新告警。
- **待办（保留 executing）**：T-04 需 1455 实际生效记录；2026-12-25 在 Spark 主检出核对，1455 仍为 `drafting 0/7`（待 1454，1454 阶段复审 `needs_fix`），`aace-dev` 尚未进入 `master`。W 保留于 `plan-1457-dev` 专树，待迁移时合入含真实合流点 M 的最新主线并复验 V-01～04。T-05 独立复审、T-06 合回 `master`/SD-01/报告与清理均未开始；AC-04、AC-05 交其 owner。`plan-artifacts/plan-1457`（3.9G，其中导出副本 target 2.5G 为可删除缓存）仅本案材料。

**2026-12-25 · 合流后排期复核。** 上述待办保留为 T-03 当时记录。已核 `master@38a98df708` 含 `67eb8bdc2d`、`941f026eec`、`6dcd2ce92c`、`8267d6e1f1`。本案仍在 `plan-1457-dev@f08b63eefe`，T-04 前置已齐，保持 3/6。迁移后须重跑 `test_real_closure_scan_equals_binder_imports`，复核 1451 重锁后每档 233 条导入与原 `466 != 464` 差异。

2026-12-25 · stage: work · PLAN-1457 r1 · outcome: execution_done（T-04 迁移与交点复验完成）· next: T-05 独立复审。
- **迁移映射**：`B=80670887db`、`W=f08b63eefe`、`M2=67eb8bdc2d`、`H=7f98e9c2a6`、`N=7d2458f2ae587e518c53b4e6adbb9016edf9e177`（`git diff --stat H..N` 严格仅本案 7 文件 `+2330/-180`；`Cargo.lock` 与 `H` 零差异）。`generated_profiles.rs` 三方合并保留 1455 EOF 守卫（`v01_config_document_1436_eof_trivia_guard_rejects_other_diffs` PASS `0.006s`）并确认 233 导入/档（`test_real_closure_scan_equals_binder_imports` PASS `0.199s`）。
- **验证摘要（`N=7d2458f2ae`，dev/debug）**：V-01 80/80 文件 SHA-256 逐字节一致；V-02 独立 `rustc` 6/6 + 最小 AV 25/25 + `--identity-override` 13 `BAD`；V-03 39/39 通过（最大新测 9.179s ≤10s）；V-04 两干净根图同且旧包读取 25/25；1464 交点 18/18（`18.923s`）；1458 会话 9/9（`7.414s`）；1459 SDK 19/19（`31.749s`）；1452 回放 16/16（首跑旧回放包因 `B..H` 语义漂移 2 败，按 `N` 重建回放包后 16/16 + 篡改负控通过）；固定组并集 `ace-aac-frontend` 156/0/3（`151.008s`）+ `ace-aac-incremental` 41/0/0（`9.748s`）`gate_passed=true`。

2026-12-25 · stage: review · PLAN-1457 r1 · review_scope: final · outcome: pass（reviewed 5/6）· next: T-06 merge。
- **复审文档**：[docs/reviews/plan-1457.md](../../reviews/plan-1457.md)（doc-only commit `52f055be1463be758595ad9bea187ab13dafb896`），冻结 `reviewed_commit: 7d2458f2ae587e518c53b4e6adbb9016edf9e177`。
- **独立重放**：`rustc` 6/6（0.301s）、最小 AV 25/25（0.346s）与覆写 13 `BAD`（0.214s）、`aace-module-dependencies.py --check`（15.636s，图逐字节一致）、Rust 11 例（`plan1457_*` 7 + 1455 EOF 3 + reopen 1，均 ≤0.316s）、1464 18/18（12.20s）、1458 9/9（6.183s）、1452 抽检（4.018s）、Python 39/39（105.917s，16 新测均 ≤9.247s ≤10s）；复核 T-04 固定组收据 `source_state == prepared_source_state == 4105f694…` 且 `gate_passed=true`，零阻塞发现。

2026-12-25 · stage: merge · PLAN-1457 r1 · outcome: pass（archived 6/6）· next: 清理专树与暂存，交 1460 合入复验。
- **合入与沉淀**：`master` 未偏离 `H=7f98e9c2a6`，复用 `N=7d2458f2ae` 冻结固定组并集与独立复审证据；在 `plan-1457-dev` 沉淀 SD-01 至 `docs/specs/auto-ac/aac-service-boundary.md#plan-1457-profile-identity` 及 `docs/guides/aace-module-dependencies.md`，发布 [docs/reports/plan-1457.md](../../reports/plan-1457.md)，更新 Design 78 与 M5 路线，`git mv` 至 `docs/plans/archive/1457-m5-aace-module-extraction.md` 并 `--ff-only` 合回 `master`（保留主检出既有无关改动 `time_shims.rs` 未触碰）。
- **守卫清理**：核实 `/home/zpm/.codex/worktrees/lang-1457` 零符号链接且工作树干净后移除工作树、空组目录、`plan-1457-dev` 分支与 `/home/zpm/autostack/plan-artifacts/plan-1457`，刷新 `.retention/policy.json`。

## 10. 待澄清事项

装配负责人在 T-01 复核定制档与默认档的入口。若发现额外依赖，先给出可独立装配的最小输入及等价证明。
