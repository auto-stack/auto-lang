---
plan_id: PLAN-1442
status: archived
feature_name: "M5 · 生成前端最小离线 SDK 与独立消费工程"
author: [Codex]
created_at: 2026-12-23
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-source-frontend.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 5
total_steps: 5
---

# [PLAN-1442] M5 · 生成前端最小离线 SDK 与独立消费工程

## 0. 变更摘要

把 [1438](../../reports/plan-1438.md) 已核验的装配闭包连同必需运行工具、消费模板和独立版本清单交给干净的 ARM64 宿主，验证移位、离线构建、换包和恢复。

## 1. 目标

只拿到交付目录和声明的系统工具，外部工程就能在新目录离线构建，运行真实生成版解析并读取结构或诊断。交付目录不依赖开发机工作树、未声明的 Cargo 缓存或 AutoParser 源仓。

## 2. 架构方案

生产侧构造版本化的最小工具包。消费工程传递源码并读取结果，执行前按接收侧固定的版本和内容摘要核对工具和生成包。沿用 1438 内层校验，外层额外声明模板、工具和运行依赖，不改原始十文件目录。

## 3. 技术栈

已有 Auto 生成模块、AV 运行工具、Rust 独立命令、离线构建的最小消费者与目录清单。只交 Linux ARM64 实测范围。

## 4. 需求分析与背景调查

[仓库总览](../../specs/overview.md) · [当前契约](../../specs/auto-ac/aac-source-frontend.md) · [Design 78](../../design/78-v06-aace-and-product-architecture.md#m4-exit-m5-start) · [执行顺序](../../design/strategy/v06-m5-delivery-roadmap.md#spark)

`tests/aac-syntax/src/m4_profiles.rs` 的 `publish_assembled_profile` 和 `reopen_assembled_profile` 已能验证五个生成模块、四个配套模块与 `manifest.json`。`tests/aac-syntax/tests/m4/generated_profiles.rs` 仍用 `profile_driver_main` 和 `run_av_auto` 在仓内证明实跑。独立工程能否在删除开发路径后照常构建和调用尚待实证。参见 [现有 SDK 边界](../../specs/language-sdk/project.md)。

**并行边界。** 新建专用示例和消费模板，只读现有装配接口。无需 1441 图、1444 缓存、事件或 UI。与 1440 分开构建，不写共享测试注册表。排除正式发行、重做标准库、动态插件和目标机装载结论。 计划簿基线 `master@004f112d4`，代码按 `aace-dev@c0db8f28f` 调查。沿用 1428 的 `profiles.locked.json` 及 `auto-parser@8125b5c`，不更换默认前端或修改其他仓。

**2026-12-24 验收范围。** 仅在 Spark Linux ARM64 开发、执行、独立复审与签收。优先并行于 1441。独立构建与实际装载只验 Linux ARM64，包身份须能区分工具与实现，错架构拒绝在本机做负控。跨端复建归 M8.5。 不要求每案同步 Windows、启动 Aunix 或交叉制备。仅平台专属项列输入、预期和后续归属，交 [M8.5](../../design/strategy/v06-m4-m13-platforms.md#m85)。Spark 必验项、已知失败、负控和批量回归规则保持。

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

- [x] T-01 · work · 新增 `tests/aac-syntax/examples/m5-frontend-sdk.rs`，接 1438 装配和运行驱动，确定最小交付清单。V-01，AC-01。
- [x] T-02 · work · 接 T-01，在 `tests/aac-syntax/fixtures/m5-sdk-consumer/` 增加独立工程及 `verify.sh`，实测隔离构建与错包。V-01、V-02，AC-01。
- [x] T-03 · work · 接 T-02，在上述脚本补更新、重开和恢复，在模板 `README.md` 写复建、部署及M8.5 交接。V-01～V-03、§6 固定组，AC-01、AC-02。
- [x] T-04 · review · 接 T-03，独立沿 §6 重验并记录差异、规约与遗留项。AC-03。
- [x] T-05 · merge · 接 T-04，核冻结并集后合入 `aace-dev`，核对批量回归到期情况，回填 SD-01 和路线，归档并按守卫规则清理。AC-04。

## 9. 复审记录

2026-12-23 · stage: new · PLAN-1442 r1 · outcome: pass · next: work（确认后从 T-01 开始）。仅完成起草，未实施，§6 尚未执行。

2026-12-24 · stage: new · PLAN-1442 r2 · outcome: pass · next: work / T-01（确认后）。按用户裁定改为 Spark 单端签收，跨端移交 M8.5。保留原状态和证据，变更涉及的验收条件按本版重核。本次修订不计执行进度。

2026-12-24 · stage: work · PLAN-1442 r2 · outcome: execution_done · next: review（T-04）。专树 `/home/zpm/.codex/worktrees/lang-1442/auto-lang`（`plan-1442-dev`），起点 `aace-dev@68a8f25d8d`；因研发线先后合入 1430/1446 与 1443，专树两次无冲突变基到 `aace-dev@5747df5bf2`、最终 `aace-dev@80f790677b`。工作提交 rebase 后为 `f8a8a3e495`、`49aecc9b80`、`59530ad224`（两次 `range-diff` 三条均等价），复核基线 `59530ad224d60f57e3b351967ed9d88a32088e2d`。`Cargo.lock` 零改动（SHA-256 `d39bed9b…9102f`）；生成器锁 `profiles.locked.json` SHA-256 `75f9376f…67730`，`auto-parser@8125b5ca…` 未变。

**交付。** 新增 `tests/aac-syntax/examples/m5-frontend-sdk.rs`（`package`/`verify`/`parse`/`reference`/`deps`/`version`；外层受信清单独立于交付目录；打包时 strip 并绑定交付字节；工具运行前自核当前可执行文件摘要；记录工具/生成器锁与来源、构建/运行宿主、目标、系统库），`tests/aac-syntax/fixtures/m5-sdk-consumer/` 标准库消费模板（离线 `Cargo.lock`、`verify.sh` 20 个独立 case、固定 Rust 参考预期、`--version <candidate>` 旁路预检且不改 `active`）和 SD-01（`docs/specs/auto-ac/aac-source-frontend.md` 的 PLAN-1442 节）。交付目录含 `tool/`、原十文件 `closure/`、`template/`、`README.md`、`manifest.m5sdk`；说明记录最小配方、字节数、失败分类、Windows/Aunix 所缺本机工具与 M8.5 重建步骤，区分研发线/产品线。

**验证（Spark Linux ARM64，`aarch64-unknown-linux-gnu`，rustc 1.100.1；最终提交 `59530ad224`）。**
- `cargo build --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk`：PASS，3.0s（`r4-build.log`）。
- `cargo test --offline --locked -p ace-aac-syntax-conformance --example m5-frontend-sdk`：10/10 PASS，套件 finished 8.50s，整命令 10.83s；逐例（测试二进制 `--exact --test-threads=1`）3.37 / 6.70 / 3.44 / 6.72 / 4.19 / 7.09 / 0.90 / 6.75 / 3.25 / 3.44s，均 ≤10s。
- 验证交付工具以普通 `test` 档构建（`--profile test`；2.41s）并 strip 后为 18,955,064 B、SHA-256 `59ed1608…415af`；`tool_source_commit=59530ad224…`、`tool_lock_sha256=d39bed9b…`、`generator_lock_sha256=75f9376f…`、`build_host/runtime_host=linux/aarch64`、`target=aarch64-unknown-linux-gnu`、系统库 `ld-linux-aarch64.so.1, libc.so.6, libgcc_s.so.1, libm.so.6`。三份交付包字节 19,391,934 / 19,688,105 / 19,681,062 B；闭包 342,363 B/10 文件、模板 85,511 B、README 4,590 B。
- 从已交模板副本到空白消费目录执行 V-00～V-03 全部 20 个 `verify.sh` case（空 `CARGO_HOME`、独立 `CARGO_TARGET_DIR`、隔离 `HOME`/`TMPDIR`；`strace -e trace=%file,execve` 检查受禁路径零回读）：全部 PASS，最大 5.954s（0.017～5.954s，均 ≤10s）。含 V-01 三配置合法、坏输入、固定独立参考、`file-mode-item` 差异与换源码生效；V-02 缺模块、替换/同名异实现工具（含外层摘要改写）、篡改生成模块并重写内层清单、外层摘要重签后内层 1438 锁仍拒绝、错宿主、缺运行依赖、移除安装工具而原路径仍在、错版本/配置、清单/模板/README 篡改；V-03 旁路坏 B 预检保持 `active=A`、A 合法与坏诊断稳定、好 B 预检/采用身份、回退 A 合法与坏输入输出等价、原十文件闭包未改写。证据在 `~/autostack/plan-artifacts/plan-1442`（`verify-final-r4/cases.log`、`package-deliveries-r4.log`、`r4-test-times.tsv` 等）。
- `cargo t ace-aac-frontend`：为满足变基基线中 1430 既有用例的前置，在 `$P/gen1-final` 显式预制 Gen1（runtime 0.12s、工具 0.18s、`prepare-gen1` 80.39s）；固定组准备 3.91s、运行 44.99s：PASS，`118` 执行通过 / `3` 既有 ignored / `0` failed，`gate_passed=true`，`source_state == prepared_source_state == 0ce6a551…8cc09`。首次冻结组尝试 `r3-group.log` 因未设 `AAC1053_GEN1_DIR` 失败 12 个 `m4::checked_events`（rate 0.003–0.082s，具名提示 prepare Gen1），该前置属基面 1430 且已由明示例行预制关闭，不改 1442 代码。`1442` 非 10 的倍数且非 M5 阶段签收，不触发全量批回归（上次收据覆盖到 1446）。

2026-12-24 · stage: review · PLAN-1442 r2 · outcome: pass · next: merge（T-05）。独立上下文复审子代理（未参与实现，只读检查代码/差异/证据账本；不代替实现者复跑）先对 `13ca9205f2` 给出 finding M-01（旁路预检需先改 `active`）与 m-01～m-09；实现者于 `8b9f905d6e` 修复并在两次变基后保持补丁等价，复审者对 `59530ad224` 确认 PASS，见 `docs/reviews/plan-1442.md`。残余非阻塞项：受信清单无签名依赖带外保管、运行库仅按 basename 检查、打包时来源字段为打包期观测（已加 `-dirty` 标记、编译期锁摘要嵌入并核验）、若干文档小瑕疵、Windows/Aunix 与真实宿主未验（交 M8.5）。AC-01、AC-02、AC-03 通过；AC-04 待 merge。

2026-12-24 · stage: merge · PLAN-1442 r2 · outcome: pass · next: none（archived）。

- **合入**：复审通过与冻结复验后 fast-forward `aace-dev@80f790677b` → `59530ad224d60f57e3b351967ed9d88a32088e2d`（`f8a8a3e495` 实现、`49aecc9b80` 接收端/验证加固、`59530ad224` 复审修复）；两次变基 `range-diff` 三条均等价，`Cargo.lock` 零改动。代码与 SD-01 仅在研发线；`master` 记录复审（`514a2dc10b`）、报告/路线/归档簿记。
- **冻结复验（`59530ad224`）**：`cargo build` PASS 2.99s；`cargo test --example` 10/10 PASS（8.50s suite；逐例 0.90–7.09s）；`verify.sh` 20/20 PASS（最大 5.954s，空缓存/隔离环境/`strace` 无回读）；`cargo t ace-aac-frontend` 在显式 Prepared Gen1 下 PASS，118 executed / 3 既有 ignored / 0 failed，`gate_passed=true`，`source==prepared=0ce6a551…8cc09`。首次固定组尝试缺 `AAC1053_GEN1_DIR` 的失败已记录并关闭。
- **发布与回填**：SD-01 已写入研发线 `docs/specs/auto-ac/aac-source-frontend.md`（PLAN-1442 节）；[报告](../../reports/plan-1442.md)、[独立复审](../../reviews/plan-1442.md)、[M5 路线](../../design/strategy/v06-m5-delivery-roadmap.md#spark)已更新；研发/产品适用范围、已验证调用者、剩余接入与 M8.5 适用项见报告 §4。
- **批量回归**：1442 非 10 的倍数且非 M5 阶段签收，不触发全量；最近收据覆盖到 1446。
- **清理**：专树 `~/.codex/worktrees/lang-1442/auto-lang` clean、零链接、与 `aace-dev@59530ad224` 同提交后移除；`plan-1442-dev` 与空组目录已删；`plan-artifacts/plan-1442` 已删（39,372 文件 / 2,887,594,875 B），保留登记已刷新，无具名持有。复核残余（带外清单托管、basename 运行库、打包期来源观测、文档小瑕疵、M8.5 跨端）非阻塞，已列报告/复审。

## 10. 待澄清事项

若 AV 暗含构建时标准库或运行目录，SDK 负责人逐项确认许可和来源，明确纳入交付或消除读取。无法隔离时保留失败并阻塞 AC-01，不更改全局工具链或仓库锁来规避。
