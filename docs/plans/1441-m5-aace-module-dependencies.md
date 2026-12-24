---
plan_id: PLAN-1441
status: drafting
feature_name: "M5 · AACE 模块依赖、装配来源与反向依赖检查"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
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

[仓库总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-service-boundary.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../design/strategy/v06-m5-delivery-roadmap.md#spark)

`scripts/split-closure.py` 服务既有拆分核对。`crates/source-cte/Cargo.toml` 列出 `ace-source-query`、`ace-av-core` 等允许的依赖并禁止反向依赖 `ace-av` 和 `ace-native`。`crates/auto-host-runtime` 是中立门面，`crates/auto-lang-ace-host` 提供实际实现。Cargo 无法独自说明 `tests/aac-syntax/src/m4_profiles.rs` 装配后的 Auto 模块和运行时注册。

**并行边界。** 独占新增脚本、装配读取示例、用例和说明。读取 [1438](../reports/plan-1438.md) 的闭包。1439 退役的工具不再作为活跃构建边。无需 1430、1432 或 1442 的新增输出。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。优先并行于 1442。按真实调用列 RACE 与 AACE、工具与运行依赖的归属，标出实现选择应透传到的入口。异机目标只核声明和依赖方向。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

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

- [ ] T-01 · work · 在新增 `scripts/aace-module-dependencies.py` 提取实际 Cargo 边，以 tree 和调用点比对。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，在同一脚本加分层规则，新建 `scripts/test_aace_module_dependencies.py` 验真反例。V-01、V-02，AC-01。
- [ ] T-03 · work · 接 T-02，在 `tests/aac-syntax/examples/m5-module-inputs.rs` 接入两套装配和负控，补 `docs/guides/aace-module-dependencies.md` 中的所有者和替换条件。V-01～V-03、§6 固定组，AC-01、AC-02。
- [ ] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [ ] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1441 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1441 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

## 10. 待澄清事项

若动态注册不能从当前源码或实跑追溯，由语言仓模块负责人标记调用点待判，补实际调用证据后方可标可移除。历史违规需独立归属，不能静默扩大允许清单。
