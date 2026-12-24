---
plan_id: PLAN-1442
status: drafting
feature_name: "M5 · 生成前端最小离线 SDK 与独立消费工程"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 0
total_steps: 5
---

# [PLAN-1442] M5 · 生成前端最小离线 SDK 与独立消费工程

## 0. 变更摘要

把 [1438](../reports/plan-1438.md) 已核验的装配闭包连同必需运行工具、消费模板和独立版本清单交给干净的 ARM64 宿主，验证移位、离线构建、换包和恢复。

## 1. 目标

只拿到交付目录和声明的系统工具，外部工程就能在新目录离线构建，运行真实生成版解析并读取结构或诊断。交付目录不依赖开发机工作树、未声明的 Cargo 缓存或 AutoParser 源仓。

## 2. 架构方案

生产侧构造版本化的最小工具包。消费工程传递源码并读取结果，执行前按接收侧固定的版本和内容摘要核对工具和生成包。沿用 1438 内层校验，外层额外声明模板、工具和运行依赖，不改原始十文件目录。

## 3. 技术栈

已有 Auto 生成模块、AV 运行工具、Rust 独立命令、离线构建的最小消费者与目录清单。只交 Linux ARM64 实测范围。

## 4. 需求分析与背景调查

[仓库总览](../specs/overview.md) · [当前契约](../specs/auto-ac/aac-source-frontend.md) · [Design 78](../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../design/strategy/v06-m5-delivery-roadmap.md#spark)

`tests/aac-syntax/src/m4_profiles.rs` 的 `publish_assembled_profile` 和 `reopen_assembled_profile` 已能验证五个生成模块、四个配套模块与 `manifest.json`。`tests/aac-syntax/tests/m4/generated_profiles.rs` 仍用 `profile_driver_main` 和 `run_av_auto` 在仓内证明实跑。独立工程能否在删除开发路径后照常构建和调用尚待实证。参见 [现有 SDK 边界](../specs/language-sdk/project.md)。

**并行边界。** 新建专用示例和消费模板，只读现有装配接口。无需 1441 图、1444 缓存、事件或 UI。与 1440 分开构建，不写共享测试注册表。排除正式发行、重做标准库、动态插件和目标机装载结论。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。优先并行于 1441。独立构建与实际装载只验 Linux ARM64，包身份须能区分工具与实现，错架构拒绝在本机做负控。跨端复建归 M8.5。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

## 5. 详细设计

1. 新增 `tests/aac-syntax/examples/m5-frontend-sdk.rs` 作为打包及运行工具，复用既有生成包校验和 AV 执行能力。在干净专树核已锁依赖，记录工具构建机、运行宿主、目标与所需系统库。分目录交付工具、闭包、消费模板、运行说明。接收预期从受信的交付清单独立传递，拒绝仅凭包内自报身份通过。
2. 新增 `tests/aac-syntax/fixtures/m5-sdk-consumer/` 模板，优先只用标准库。从交付目录复制到空白消费目录，隔离网络、开发目录、用户配置、Cargo 缓存和原 target。新建空目录构建模板，用安装的相对路径工具读取消费方运行时才提供的源码，实际装配、解析并输出可独立核对的结构和诊断。记录加载路径并核无隐藏回读。
3. 更新在旁路新目录预检，原版可继续使用。配置、工具版本、清单、宿主或模块不符均在使用前拒绝。成功切换再主动回退，重开旧版比对。交付最小配方、大小及失败分类，列明 Windows 与 Aunix 所缺的本机工具和重建步骤。

交付时在上述路线回填提交、已验证的调用者、剩余接入和 M8.5 适用项，单独标明研发线与产品线的适用范围。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-source-frontend.md` | 装配目录在仓内重开 → 声明运行依赖的最小离线消费及回退 | 外部宿主不能隐式借用研发环境 | AC-01、AC-02 |

## 6. 测试设计

以下为 Spark Linux ARM64 待执行项。work 与 review 运行定向验证和受影响完整组，merge 按冻结差异核最终并集。记录实际输入、命令、首败、重放、发现与执行数、排除原因及耗时。空集、平台阻断和未执行均不计通过。

`cargo build --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk`，`cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk`，`cargo t ace-aac-frontend`。在 `$P` 执行新增 `tests/aac-syntax/fixtures/m5-sdk-consumer/verify.sh` 的已交副本，空 `CARGO_HOME`、独立 `CARGO_TARGET_DIR`，在模板执行 `cargo build --offline --locked` 及新进程运行。生成器与工具分别记录锁和来源，不能沿用 1438 的临时锁例外。

| ID | 输入与实际路径 | 独立预期和反控 |
|---|---|---|
| V-01 | 用 scalar、auto-plain 及含 Overlay 的 auto。独立目录接收后改路径且禁用源目录访问，传入相同合法表达式和后改的坏输入 | 对照固定样本的独立 CST 或 AST 及实际错误位置，核配置标识和 Overlay 差异。用以 `#[script]` 起始、main 返回 42 的同一文件核 auto 与 auto-plain 的 `file-mode-item` 差异。换源码结果随之变化，空缓存仍成功，不以工具自报版本代替运行 |
| V-02 | 删模块、替换工具、篡改模块并重写内层清单、混入错宿主、同名异实现工具、缺运行依赖，再移除安装工具且让原路径存在 | 接收端逐项具名拒绝，不能从仓内、PATH 或旧安装暗中补件。绕过外层摘要时同名异件反例应暴露 |
| V-03 | 在 A 可用时预检坏 B、安装好 B，再回到 A，每步从独立消费进程读同一批样本 | 坏 B 不影响 A。好 B 的实际采用身份和预期相符。回退 A 后结构及诊断和初次一致，原十文件目录未被改写 |

## 7. 验收标准

- AC-01 · work · V-01、V-02 证明从已交目录能隔离构建并实跑，声明之外的依赖无暗中回退。
- AC-02 · work · V-03 证明失败更新不破坏原版，给出可重建和回退的消费说明。
- AC-03 · review · 独立复核 AC-01、AC-02 的真实调用、负控和兼容边界，核格式、告警、遗漏与 SD-01。
- AC-04 · merge · Spark 冻结复验通过，回填研发提交、规范和 M8.5 适用项，按仓规归档清理。

## 8. 执行步骤

确认后在 Spark 显式从含基线的 `aace-dev` 建 `plan-1442-dev` 专树 `~/.codex/worktrees/lang-1442/auto-lang`，记录实际起点和差额。跨仓用真实同级检出，禁用链接。登记 `P=~/autostack/plan-artifacts/plan-1442`，验证副本与输出仅放该目录。计划状态在 Spark `master` 维护。

- [ ] T-01 · work · 新增 `tests/aac-syntax/examples/m5-frontend-sdk.rs`，接 1438 装配和运行驱动，确定最小交付清单。V-01，AC-01。
- [ ] T-02 · work · 接 T-01，在 `tests/aac-syntax/fixtures/m5-sdk-consumer/` 增加独立工程及 `verify.sh`，实测隔离构建与错包。V-01、V-02，AC-01。
- [ ] T-03 · work · 接 T-02，在上述脚本补更新、重开和恢复，在模板 `README.md` 写复建、部署及M8.5 交接。V-01～V-03、§6 固定组，AC-01、AC-02。
- [ ] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [ ] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1442 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1442 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

## 10. 待澄清事项

若 AV 暗含构建时标准库或运行目录，SDK 负责人逐项确认许可和来源，明确纳入交付或消除读取。无法隔离时保留失败并阻塞 AC-01，不更改全局工具链或仓库锁来规避。
