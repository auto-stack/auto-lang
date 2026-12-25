---
plan_id: PLAN-1448
status: archived
completion_kind: delivered
feature_name: "M4 · Gen0 通过直接 AC 与 Cranelift 构建 Spark 原生 Gen1"
author: [Codex]
created_at: 2026-12-24
updated_at: 2026-12-24
plan_revision: 2
supersedes_spec_components: [docs/specs/auto-ac/aac-hosted-profile.md]
new_spec_components: []
touched_goals: []
affects: [auto-lang/auto-ac]
current_step: 6
total_steps: 6
---

# [PLAN-1448] M4 · Gen0 通过直接 AC 与 Cranelift 构建 Spark 原生 Gen1

## 0. 变更摘要

2026-12-24 · r2。本案交付 Auto/Native 的标准 AC → Cranelift 路径，供 1449 的 `debug` 使用。独立探针不增加公开模式，也不接 rustc 的其他代码生成后端。

2026-12-24 · r1。用户同意优先验证跳过 A2R 和 rustc 的 Gen1 制备路径。本案可立即与 [1447](1447-m4-aace-gen1-preparation-cache.md) 独立开工，交可执行的编译器与真实来源证据。

## 1. 目标

在 Spark Linux ARM64 上用 Gen0 的直接 AC 构建与现有 compile-only 同源的完整语义入口。运行这个新 ELF 处理原始 Auto 用例，取得可独立核对的报告、错误和 ABC，供 [1449](../1449-m4-aace-gen1-build-modes.md) 接入 `debug`。

## 2. 架构方案

保留 `probe-native-compile` 旧入口，新增独立的 Spark 探针路径。输入为 `semantic_modules()` 加 `COMPILE_DRIVER_SOURCE`，经 Linux AC 装配、检查、降层、MIR 准入、Cranelift、ELF 发射与 LLD 链接。用实际 ELF 的摘要、进程和输出证明运行者。基线 A2R 在隔离目录独立制备，仅作对照。

## 3. 技术栈

Rust Gen0、Auto 语义驱动、`ace-aac-host-conformance`、`ace-native`、现有 Cranelift 和 ARM64 运行库。只需 stable。Rust 用于构建 Gen0 和探针，限制 A2R、rustc 的范围是该探针生成 Gen1 的阶段。

## 4. 需求分析与背景调查

[Design 78 §2.2](../../design/78-v06-aace-and-product-architecture.md#m4-gen1) · [M4 第五批](../../design/strategy/v06-m4-delivery-roadmap.md#gen1) · [规范总览](../../specs/overview.md) · [1406 复建](1406-m35-spark-aac-native.md) · [Host 规范](../../specs/auto-ac/aac-hosted-profile.md) · [Linux 原生平台](../../specs/auto-ac/linux-native-platform.md)

- 已核 `aace-dev@68a8f25d8`。`tests/aac-gen1/src/lib.rs::compile_gen1_compile` 走 A2R。旧 `src/bin/probe-native-compile.rs` 取 `gen1_modules()` 全树，调用 `build_hosted_collections_checked`，其链接路径发射 COFF，失败可打印后正常返回。空退出码、boot 和全树探针都不证明当前 Spark 入口。
- 1053 曾记录 `core_atom_bound.bind_body` 分析约 34 MiB，普通限额 16 MiB。后续源码已拆分函数。[1143](../../specs/auto-ac/aac-certification.md) 的 Windows 固定点和 [1404](../../reports/plan-1404.md) 的 ARM64 能力不能判定当前入口成功或失败。先在冻结版定位第一处拒绝。
- 独占 `tests/aac-gen1/src/bin/probe-native-compile.rs` 和新增同级子目录 `probe-native-compile/` 的实现、测试。可在 `crates/native/src/linux_lang.rs`、相应 ARM64 发射与运行库范围修复经实测定位的必要缺口，逐项补最小反例并复核其他消费者。写前核并发所有权。只读 `lib.rs`、`prepare-gen1.rs`、`gen1-worker.rs`、语义模块和 1430/1446 在途文件，不改 Cargo 清单、锁、共享准入及 1447 缓存。不依赖 1430、1432、1447、Parser 或 M5 交付。

## 5. 详细设计

1. 枚举并对比 A2R 与直接 AC 的模块名、内容、入口、标准库、能力、预算、目标与 provider。用户编译器主体逐份同源，后端专属库差额逐项列明。不得删模块、切换为缩减 driver 或将用例交给 Gen0。
2. 参照 `crates/aac-bridge/tests/spark_hosted.rs`，从 `sys_product_backend(..., AssemblyBackend::Ac)`、`build_stdlib_ac_linux_for_target(TargetDesc::LINUX_AARCH64, ...)` 起核实际入口名、可达导入及授权，使用真实运行库与链接器。验证 `Ready`、链接凭据、ARM64 ELF、依赖与实际运行。逐阶段保留拒绝类别、函数、开销与限额。新探针路径失败须非零退出，不能留下可消费成功记录。
3. 保持 `MAX_VERIFY_ANALYSIS_BYTES`、ABC 上限、所有权检查、平台权限、陷阱、清理和时限。不得冒领 AGE 能力。若超过预算，先定位当前热点及触发输入。需要改共享 HIR、语义模块、验证合同或跨案文件时按 §10 交接，保留失败重放，不能标交付。
4. 探针交独立产物与结构化记录，至少含来源提交、模块清单摘要、实际编译路径（直接 AC）、代码生成后端（Cranelift）、目标、运行库、工具、授权、链接凭据摘要、ELF 摘要、分段耗时及失败阶段。成功仅在输出完整后发布，坏目标、丢件、超时须停止并回收。禁止伪造旧 `compile.manifest`。交 1449 的是可在新专树从源码复建的入口与记录格式，正式发布和 Worker 接线归 1449。
5. 合入时更新 M4 第五批本行与 Design 78 对应范围，保留全树自举、整套 AACE 和平台验证的原边界。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-hosted-profile.md | 从 ARM64 Host 客户端扩至经直接 AC 实际构建并执行的 Gen1 语义入口，列明能力、拒绝和未开放面 | 分开宿主工具与其编译出的用户目标 | AC-01、AC-02 |

## 6. 测试设计

进度与实测范围见 §9。按 1406 §9 在本案独立准备工具和三库。先执行 `cargo test --offline --locked -p ace-aac-bridge --test spark_hosted -- --test-threads=1` 验环境，另以 `target/debug/prepare-gen1 "$P/reference"` 建原始对照。T-01 后运行下列拟交入口。

```bash
cargo build --offline --locked -p ace-aac-gen1-conformance --bin probe-native-compile --bin abc-av-run
cargo test --offline --locked -p ace-aac-gen1-conformance --bin probe-native-compile
target/debug/probe-native-compile --spark-compile "$P/native"
```

| 用例 | 操作及独立判据 | 验收 |
|---|---|---|
| V-01 | 核对主体闭包及实际发射链。预构建工具后隔离 Rust 生成物、rustc 和旧编译器，记录生成阶段子进程及后端调用，同时核实直接 AC 与 Cranelift 两项身份。单写 `debug` 标签不能代替实际生成证据。ELF 头、链接库、授权和运行中的映像与本轮记录一致。拦截直接发射必须失败 | AC-01 |
| V-02 | 对新 ELF 经 `run_compile_case` 或等价受控进程执行 `AAC1047_HIR=mir`。输入 `fn main() int { return 2 + 3 * 4 }` 及返回 257 的变体。核 `MIR aac.base-mir/1` 声明长度与本次 ABC 字节数。以 `target/debug/abc-av-run <abc> [owner-module]` 按真实 owner 验证并在 AV 独立执行，读取 JSON 的 `value` 为 14、257。核来源、摘要和报告随输入改变，不能只看进程低字节 | AC-02 |
| V-03 | 在 `verify` 和 `mir` 分别引入未定义名 `missing_name`，报告须有 `ERROR`。对照原文和同版基线核错误阶段、原因及适用的作者跨度，原目录残留的有效 ABC 不得被复用。随后重跑合法例得 14。改变一次语义输入，比较基线与原生的报告、受检结果和 ABC，保留非预期差异 | AC-02 |
| V-04 | 错架构或缺运行库、缺实际所需权限、链接失败、错 ELF、取消各有可辨拒绝，无冒用上次成功件，无半成品准入。恢复原条件后重建并运行。核资源边界未上调，旧探针调用保持兼容 | AC-01、AC-02 |
| V-05 | 同输入、同预算、全新目录成对测原基线和直接 AC。分报检查、降层与验证、发射与链接、启动、单例和连续小批时间，列次数、中位和范围。保留变慢样本，交 1449 判断适用场景 | AC-02 |

work、review 跑定向用例及 `cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge ace-native`，若真实改动涉及 lowering 或 AV 补 `ace-lowering`、`ace-av` 和相应消费者。merge 核冻结并集。单列排除与空集。`spark_hosted` 的小客户端结果仅证明环境。

## 7. 验收标准

- AC-01 · work · V-01、04 证明 Gen0 将完整同源语义入口直接编译为可执行 ARM64 ELF，未调用 A2R 或 rustc 生成 Gen1，授权和预算不放宽，无失败回退。
- AC-02 · work · V-02～05 真实使用该编译器，正反例、ABC、恢复和独立执行符合判据，交可复建命令、直接 AC 与 Cranelift 的来源清单和性能实测。仅识别阻塞不算通过。
- AC-03 · review · 独立重建，复核源闭包、实际调用及清单，另选 `81 - 38` 验 43，复现一个拒绝和一次恢复，核 SD-01、告警、格式、遗漏和限额。
- AC-04 · merge · 冻结复验通过，交可单独合入的提交和新树复建方法，未依赖 1447 工件。

## 8. 执行步骤

仅在 Spark 实施。开工时从含已核输入的 `aace-dev` 显式创建 `plan-1448-dev` 专树 `~/.codex/worktrees/lang-1448/auto-lang`，记录起点和差额。登记 `P=~/autostack/plan-artifacts/plan-1448`，缓存、临时输入、收据和日志限本案目录，不建链接。计划簿记留在 Spark `master`。按下列编号跟踪，完成时在 §9 记录命令、提交、首败、复验、数量、排除与耗时。

- [x] T-01 · work · 在 `probe-native-compile.rs` 增加 Spark 独立参数和闭包对照，核平台入口及原始阻塞。V-01，AC-01。
- [x] T-02 · work · 接 T-01，在新子目录接直接装配、MIR、Cranelift 与 ELF，定位并修复 §4 内必要缺口，记录真实链接身份与失败。V-01、04，AC-01。
- [x] T-03 · work · 接 T-02，新增探针进程与 ABC 断言、拒绝后恢复和禁回退反控。V-02～04，AC-02。
- [x] T-04 · work · 接 T-03，完成 §6 分组与对照计时，在 `docs/guides/gen1-direct-ac.md` 交复建入口和适用边界。V-05，AC-01、02。
- [x] T-05 · review · 接 T-04，独立重放并核完整来源和限额，记录结果。AC-03。
- [x] T-06 · merge · 接 T-05，核冻结并集和批量回归到期，合入 `aace-dev`，落实 SD-01、路线、归档及守卫清理。AC-04。

## 9. 复审记录

2026-12-24 · stage: new · PLAN-1448 r1 · outcome: pass · next: work / T-01。用户同意第五批方案。仅完成立案，§6 未执行，当前直接 AC 能否通过仍待实测。范围见 Design 78 §2.2 与本案 §1～8。

2026-12-24 · stage: new · PLAN-1448 r2 · outcome: pass · next: work / T-01（可与 1447 并行）。按用户确认的两种构建模式修订 [Design 78 §2.2](../../design/78-v06-aace-and-product-architecture.md#m4-gen1) 与本案交接及验收。仍为 drafting 0/6，未实施、未运行 §6。

2026-12-24 · stage: work · PLAN-1448 r2 · 进度核对。Spark 已从 `aace-dev@3833e43316` 建立 `plan-1448-dev` 专树，已开始准备 ARM64 运行库，待核对闭包与原生入口。T-01 执行中，0/6，尚未记入验收结果。

2026-12-24 · 在途核对（14:50，Spark）。原探针首拒 `mir.mut-conflict`。专树的 `native/direct-ac-record.json` 已记录 `direct-ac`、`cranelift` 和 AArch64 ELF，输入 66 个模块，装配后 94 个。V-02/03 开发对照中，14 和 257 的 ABC 分别为 280 B 和 140 B，均与原路径逐字节相同，AV 执行值一致。错误输入报 `bind.unresolved`，合法重试得 14。V-05 三组直接生成耗时 102.76、100.41、103.54 s，原路径为 101.04、100.77、103.99 s。只有原路径启用 `strace`，当前样本未显示明显提速。待汇总隔离与拒绝验证、固定组和同条件计时。以上为未提交版本的局部记录，§8 暂记 0/6。



### stage: work · PLAN-1448 r2 · 2026-12-24 · outcome: pass（工作部分）· next: review / T-05

**树、基面与写入**

- 从开工时 `aace-dev@3833e43316` 显式建专树 `/home/zpm/.codex/worktrees/lang-1448/auto-lang`（`plan-1448-dev`），无跨仓依赖；起点即 `3833e43316`。登记 `P=/home/zpm/autostack/plan-artifacts/plan-1448`，运行库、工具、输入、日志、脚本、暂存与收据都在同案目录，未建链接。工作提交 **`931f85fb7e`**（`feat(aac): direct AC to Cranelift Spark Gen1 compiler probe (Plan 1448)`）；T-01～T-04 完成，M4 第五批行/Design 78/归档/清理归 T-06。
- 写入：`tests/aac-gen1/src/bin/probe-native-compile.rs` 与新增同级子目录 `probe-native-compile/{spark.rs,tests.rs}`；`crates/native/src/linux_lang.rs`、`crates/native/src/closures_lower.rs`、`crates/native/src/closures_driver.rs`（ARM64 平台发射与准入，均补回归测试/上下文）；必要共享修正 `crates/lowering/src/hir_adapter.rs`（文本临时视图在消费后释放，见首败）；新增 `docs/guides/gen1-direct-ac.md`；SD-01 落 `docs/specs/auto-ac/aac-hosted-profile.md` §10 `<a id="spark-gen1-direct-ac">`。未改 Cargo 清单/锁、语义模块、公共模式选择、1447 缓存或 1430/1446 在途文件。`probe-native-compile.rs` 旧单参数行为保留；新文件经 rustfmt，旧大文件保持原格式（基线已有 rustfmt 漂移）。

**T-01 / T-02 实现与首败**

- T-01：`--spark-compile <new-abs-dir>` 独立于旧 `probe-native-compile <scratch>`；闭包对照用 `assemble_stdlib_sys_inputs` 分别以 `AssemblyBackend::A2R` 与 `Ac` 装配同 66 个输入（`semantic_modules()` 65 + `semantic_driver.at`）并逐模块比较。两者均得 94 个装配模块、摘要相同 `afd04d7209a1efd476e53c356e22d4af7b120c880e0c9a71119607d8a477fac2`；`only_a2r`/`only_direct_ac`/`content_diff_modules`/`provider_diff_modules`/`provider_selection_diff_modules` 均为空（当前闭包没有后端专属库）。旧探针原阻塞为 `mn.admit.mir: mir.mut-conflict`（`Admit("mir", Invalid { code: "mir.mut-conflict", message: "move-in argument \`vnm\` conflicts an active borrow" })`），定位到 `d_p3_appm11_desugar_gen_dg_strip_iter_moves` 的调用形状 `dg_replace_ident(out, vnm + ".move", vnm)`；根因是 lowering 把文本操作数临时视图只保留到语句末尾，导致后续实参 move 时借用仍活跃。`hir_adapter` 在 `StrCmp`/`StrLen`/`StrLenBytes`/`StrCharAt`/`StrSlice`/`TextConcat` 消费后释放操作数临时视图（slice 结果视图保留），并补 `crates/native` 回归用例 `text_concat_temp_view_releases_before_later_move_argument`（0.06s 通过）。
- T-02：新探针路径由 `build_stdlib_ac_linux_for_target_traced(TargetDesc::LINUX_AARCH64, ...)` 接直接 AC 装配/检查（`compile_assembled_aggregates_inputs`）→ 共享 MIR（`lower_checked_closures` / `units_from_checked_with_platform`）→ Cranelift ARM64 ELF 对象（`emit_unit_elf_for`）→ `link_arm` 静态链接（LLD + `libace_collections_runtime.a`）。继续暴露的缺口逐项修复：`fn signature component Some(U64) is outside the native closure source ABI`（`d_p3_stdm4_conv_from_int`）→ 平台授权路由的 `fn_signature_domain` 接纳该路由类型表已允许的宽标量（I64/U64/I8/U8/U32/F32/F64），补测试 `platform_route_emits_wide_scalar_signatures_and_i64_negation`（0.08s 通过）；`PLAN-961 typed numeric emission awaits the numeric backend unit`（同单元 I64 取负）→ closures 发射补 checked I64 取负（MIN trap -30）与 F32/F64 取负。为 `linux_lang` 加 `DirectAcTrace`/`*_traced` 入口记录真实 `granted_caps`、可达导入、unit 数与各阶段耗时/最后阶段；原公共 `build_stdlib_ac_linux_for_target`/`build_stdlib_ac_linux` 签名与行为不变。权限未放宽：前端 64 MiB、输入 4 MiB、MIR 验证 16 MiB、链接输入 128 MiB 原值；`AGE_ELEM_VIEW_CAPABILITY` 不声明；12 项请求中实际可达授权仅 5 项（`platform.file`、`platform.mem`、`platform.file.path`、`platform.env`、`platform.clock`）。
- 成功记录（`$P/native/direct-ac-record.json`，`gen1.direct-ac/1`）：`compile_path=direct-ac`、`codegen_backend=cranelift`、`target=aarch64-unknown-linux-gnu`、`abi=aapcs64/priv-i32-bool-v1`、`arm=closures-platform-linux`、`runtime_generation={a2r:false,rustc:false}`、94 装配模块/2318 units、实际授权 5 项、链接收据摘要/节选、预算；ELF `aac-gen1-direct.elf` 13,075,192 B，blake3 `b62dd867a1bce3ed0f9f27a3056631b5c4fd0be06a19a11453b426f91314c6e0`，sha256 `0636b80c23dc667274a0c67c9168fbb36508f8847fdfaabea9f53580c6accd01`；`readelf -hW -lW` 为 ELF64 LS B EXEC/AArch64、静态且无 PT_INTERP。运行库 blake3 `1b0f8f00bcc282004d8dadb3276cfee8a606033ea710bedc6caf7b4c0e24fad1`；LLD 23.1.5（sha256 `d15019606d781d75…`）；探针二进制身份记入记录，无旧 `compile.manifest` 伪造件。成功只在 ELF/收据/暂存回收/记录全完成后发布；失败只写 `direct-ac-failure.json`（含阶段、代码、消息、阶段 trace、预算与 runtime 摘要），非零退出并清理 `.stage-1448`。

**V-01～V-05 工作实测（Spark Linux ARM64）**

- V-01：隔离环境 `PATH=/usr/bin:/bin`、`RUSTC=/bin/false`、`CARGO=/bin/false`、无旧编译器目录下 `--spark-compile "$P/native"` 仍成功；`strace -f -e trace=execve` 共 9 次 exec：probe、`git rev-parse HEAD`/`git status --porcelain`，其后均为 `ld.lld`/其 `rust-lld` 的 `--version` 与链接调用，**无 rustc/A2R/cargo**。记录 `tools.frontend=ace-core/source packages AC assembly`、`lowering=ace-lowering shared MIR`、`codegen=cranelift (ARM64 ELF objects)`、`runtime_generation` 声明与 `strace` 互证。负控：链接器退出 42 → `link/mn.infra`；链接器输出坏/错架构 ELF → `link/mn.admit.elf`（`not executable`）；均非零退出且目录只有失败记录；未发生 A2R/rustc 回退。
- V-02：直接 AC 与基线对 `14`(280 B, ABC sha256 `862944cb…`)、`257`(140 B, `1f922985…`)、`43`(210 B, `a299d418…`)、`17`(280 B, `68ba8148…`) 的报告与 ABC 逐字节一致；`abc-av-run` 独立读出 `value=14/257/43/17`，报告 `MIR aac.base-mir/1 <n>` 的 `<n>` 等于实际 ABC 字节数。来源/摘要随输入改变。
- V-03：`missing_name` 在 verify 与 mir 均报 `ERROR bind.unresolved 0 23..35`，与基线同字节；失败不写新 ABC；同目录保留上次有效 ABC（sha `862944cb…`/mtime 未变）时报告仍为 `ERROR`（消费者忽略旧件），随后合法重跑得 280 B/`14`；verify 合法报告的 `hir(schema: "auto.hir.core.draft", …)` 与基线逐字节相同；`2+3*5` 的报告/ABC 与基线一致，无非预期差异。
- V-04：缺运行库 → `runtime/runtime.env`；未知能力 `platform.mem,av.aggregates/1` → `authorization/caps.request`；错架构 x86-64 归档 → `target_gate_rejected/mn.unsupported.target-runtime`（点 ELF machine 62 vs 183）；缺真实所需权限（仅请求 `platform.mem`）→ `authorize/mn.unsupported.host.unauthorized`（点名 `platform.file` 与 `auto.platform.file.close.v1`）；链接器失败 42 → `link/mn.infra`；坏 ELF → `link/mn.admit.elf`；`MN818_TEST_LINK_WALL_MS=800` + 慢链接器 → `link/mn.infra`（`exec deadline exceeded … cleanup completed=true`，进程树回收）。以上目录均无 `aac-gen1-direct.elf`/`direct-ac-record.json`/链接收据。恢复原条件重建 `$P/native` 成功并重跑 `14`、`257`、错误与恢复例正常。旧探针最终调用 `probe-native-compile "$P/legacy-final"` 仍接受单绝对目录、退出 0：`PROBE assembled ok: modules=80` 后 `PROBE native link REFUSED … Infra("rust-lld.exe not found under sysroot …")`（旧通道已越过原 `mir.mut-conflict`，停在其 PE 链接工具缺口）；旧调用合同未改。预算常量保持原值且 `age_caps:false`。
- V-05：同机串行、同输入、全新目录成对 3 次（A2R `prepare-gen1` compile-only 对直接 AC）：墙钟基线 101.04/100.77/103.99 s（中位 101.04，范围 100.77–103.99）；直接 AC 102.76/100.41/103.54 s（中位 102.76，范围 100.41–103.54），中位差 +1.72 s（差范围 −0.45–+1.72），**保留变慢样本**。基线按 `strace -tt` rustc 启动点分：装配+检查+A2R 发射 58.39–59.87 s，rustc+链接 40.90–44.23 s；直接 AC 3 次分段（ms）assemble 129–131、closure_compare 293–334、check 17411–17579、authorize 5–6、lowering 5583–5795、units_admit 26020–27964、emit 42467–43519、link 736–792、publish 1–2。产物作编译器：启动最小拒绝路径基线中位 0.0021 s（0.0016–0.0031）/直接 AC 0.0040 s（0.0026–0.0045）；单例 `14` 基线 0.231 s（0.229–0.251）/直接 AC 0.767 s（0.759–0.817）；连续 5 小批（14/257/43/17/42）基线 1.198 s（1.177–1.201）/直接 AC 3.728 s（3.721–3.749），逐例报告/ABC 相同。直接 AC 冷建中位略慢约 1.7 s、单例运行慢约 3 倍（仍远低于 8 s 预算）；不把直接 AC 外推为更快或外推到 M7/M8.5；交 1449 判断适用场景，指南 `docs/guides/gen1-direct-ac.md` 已交复建入口、记录格式、拒绝/恢复、适用边界。

**实际测试组、数量、排除与耗时**

- `cargo test --offline --locked -p ace-aac-bridge --test spark_hosted -- --test-threads=1`：2/2 通过（2.93s），环境验通。
- `cargo test --offline --locked -p ace-aac-gen1-conformance --bin probe-native-compile`：5/5 通过（0.50s）：闭包对照、能力只窄化、ELF 门、空目录门、缺运行库拒绝且无成功记录。
- `cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge ace-lowering --prepare-only --out P/gates/work-prep4`（3.828s）后 `--run-prepared ... --out P/gates/work-run6`：driver 11.428s（墙钟 12.867s）；**ace-aac-gen1 27/27 通过、13 原 ignore 排除/未计通过**；**ace-aac-host 15/15**；**ace-aac-bridge 11/11**；**ace-lowering 12/12**；`not_run=[]`。`AAC1053_GEN1_DIR=$P/reference`（compile-only 参考件）供 gen1 编译入口测试。工具准备的 `--debug-tools` 组（含 ace-native）在 Linux 因 `toolchains.json` 的 Windows `.lib` 静态工件名失败（已准备 10 工具后 `prepared tool artifact missing`），故工作阶段用上述无工具组 + 等价直接测试；**merge 须在冻结并集复核此限制**。
- `cargo test --offline --locked -p ace-native --lib --test spark_object_1390 --test spark_elf_1391 --test spark_runtime_1404 -- --skip audit1027_utf_02 --test-threads=1`（设 `M35_RUNTIME_DIR`、`M35_X86_RUNTIME_DIR`、`M35_ABI_DIR`、`ACE_LINUX_TEXT_OBJECT`，x86 三库 1.15s）：lib **57 通过/0 失败/2 原 ignore/1 过滤**（过滤 Windows `audit1027_utf_02`）；`spark_object_1390` **5 通过**；`spark_elf_1391` **4 通过**（0 失败/7 条件/原 ignore）；`spark_runtime_1404` **0 执行/12 原 ignore**（显式 Spark 集成）。全 `ace-native --lib --tests` 尝试发现 24 个既有 Windows 目标集成测试因本机未装 `x86_64-pc-windows-msvc` 而红（非本案改动；按 1406 §9 的子集与排除单列），未计为通过。
- lowering/AV 消费者：`cargo test --offline --locked -p ace-av-core --lib` **143/143 通过**（0.08s）；`cargo test --offline --locked -p ace-av --test conformance --features ace-av/test-case-batch av_closures_source` **32/32 通过**（0.24s）；`p1297_conformance_c_002_str_concat_input_case` **1/1 通过**；`stdlib_asm_972_conv_from_int_av` 过滤未选中（0 执行，不宣称）。`ace-av` 固定组因工具准备（Windows 工件）未能整体运行，未宣称整组。
- 首败/环境失败保留：旧探针 `mir.mut-conflict`（见上）；直连 `U64` 签名与 `NegT` 两处（已修）；`cargo t` 首轮未带 prepare 报 `PREPARATION_REQUIRED`；工具准备失败（上述）；一次 shell `export P=...` 同命令展开导致 `AAC1053_GEN1_DIR=/reference`（失败后改为分条 export，`work-run6` 修正）；直接 AV 尝试中 `stdlib_asm_972_conv_from_int_av` 过滤 0 选择已单列。

**交接与待办**　T-01～T-04 与 AC-01/AC-02 工作证据在 `plan-1448-dev@931f85fb7e`；头号风险是共享 `hir_adapter` 临时视图释放与 native 宽标量/取负扩展，需 T-05 独立复核其他消费者与限额。待 T-05 review（AC-03：独立重建、复建 81−38→43、复现一个拒绝与恢复、核 SD-01/告警/格式/遗漏/限额）与 T-06 merge（AC-04：冻结复验、新树复建、独立提交、合入 `aace-dev`、更新 M4 第五批行/Design 78、归档与清理）。`

2026-12-24 · stage: review · PLAN-1448 r2 · scope: final · outcome: pass · reviewed_commit: 931f85fb7e · base: aace-dev@3833e43316 · next: merge / T-06。独立复审子代理（独立上下文，未参与实现）见 [正式复审](../../reviews/plan-1448.md) 与工作树 docs-only 提交 `94aefac34c`。独立清洁重建 runtime 1.00s/congformance 5.23s；隔离 rebuild 101.881s、记录 `source_commit=931f85fb7e…`/`source_dirty=false`、ELF sha256 `0636b80c…` 与提交前一致、9 次 execve 无 rustc/A2R；新 `81 - 38`→43（报告/ABC 与基线逐字节同）、`14`、`missing_name`、缺权限/缺运行库/未知能力三拒绝、恢复重建+43；probe 单测 5/5、native 新回归 2/2、av-core 143/143、av closures 32/32。R-01～R-06 为低风险/信息项：R-02/R-03/R-04/R-06 随 docs-only 收紧指南/SD-01，R-01/R-05 由 merge 冻结并集与新树复建标注处置；无阻塞。SD-01/指南与行为一致，新文件 rustfmt clean、`git diff --check` clean、无新增告警。已知限制：`cargo t --debug-tools` 工具准备在 Linux 因 Windows `.lib` 工件名不适用；`ace-native` 全 `--tests` 含 24 个既有 Windows 目标测试红，`ace-av` 整组未整体跑；留待 T-06 冻结并集/新树复建并单列。待 T-06 merge（AC-04）。

2026-12-24 · stage: merge · PLAN-1448 r2 · outcome: pass · prepared/landed/canonical_verified/archived/cleaned。独立复审 pass（`docs/reviews/plan-1448.md`，工作树 docs-only `94aefac34c`）。变基当前 `aace-dev@1d49876c01`（含已合入 1447 变更）：`git range-diff 3833e43316..94aefac34c aace-dev..HEAD` 2/2 `=`，实现 `931f85fb7e→1b5f037d9c`，复审文档 `94aefac34c→60a30cab18`；工作树 clean，`git diff --check` 干净。冻结提交 `60a30cab18` 上重建工具/参考：runtime-dev 0.11s、conformance 8.64s、`prepare-gen1 "$P/frozen-reference"` 83.938s（A2R compile-only 对照）；`--spark-compile "$P/frozen-native"` 100.395s、`source_commit=60a30cab18`、`source_dirty=false`、ELF sha256 `0636b80c…` 与提交前逐字节同。冻结固定组（`cargo t ace-aac-gen1 ace-aac-host ace-aac-bridge ace-lowering`，`--prepare-only` 21.147s + `--run-prepared`）：**gate_passed=true**、`source_state == prepared_source_state == 2bd9396cb0074daa88a4d3fd7c275711346c019066eec8d12149e2e7513f2c8b`、driver 9.940s；ace-aac-gen1 **41/41**（13 原 ignore 排除/不计）、ace-aac-host **15/15**、ace-aac-bridge **11/11**、ace-lowering **12/12**、`not_run=[]`。冻结新用例：`14`/`257`/`43`/`17` 报告与 ABC 与冻结参考逐字节同、AV 得值 14/257/43/17，`missing_name` 报 `bind.unresolved 0 23..35`。冻结直接消费者：`ace-native --lib --test spark_object_1390 --test spark_elf_1391 --test spark_runtime_1404 --skip audit1027_utf_02` → lib 57/0/2 ignored/1 filtered、object 5/5、elf 1+3、runtime 0/12 ignored；`ace-av-core --lib` 143/143；`ace-av` conformance `av_closures_source` 32/32、`p1297_conformance_c_002_str_concat_input_case` 1/1。`cargo t --debug-tools` 工具准备在 Linux 因 Windows `.lib` 静态工件名仍不适用（工作轮 10 工具后 `prepared tool artifact missing`），故冻结并集采用无工具完整固定组 + 等价直接消费者测试并单列；`ace-native --lib --tests` 全量含 24 个既有 Windows 目标测试（本机未装目标）不计通过；`ace-av` 整组未整体跑。R-01～R-06：复审 pass 后 docs-only `60a30cab18` 收紧 R-02/R-03/R-04/R-06 文案（`host_imports` 模块级全集 vs 生效 `granted_caps`、`publish_ms` 口径、运行库归档摘要随清洁构建变化、平台宽标量集合）；R-01 已由冻结提交 `source_dirty=false` 重建与同 ELF 处置，R-05 共享 lowering 修正已披露并由冻结 lowering/AV 消费者覆盖，report/复审留存。AC-04 新树复建：从交付提交 `60a30cab18` `git worktree add --detach "$P/new-tree/auto-lang"` 构建 runtime-dev 1.28s、conformance 40.36s、`--spark-compile "$P/new-tree-native"` 100.117s（`total_ms=99784`，`source_commit=60a30cab18`/`source_dirty=false`）；新树 ELF 13,075,208 B sha256 `ef5907e9…`（不同树路径的 debug 段差异），`14`/`43` 的报告/ABC 与冻结参考逐字节同、AV 得 14/43；新树验证后已移除。落地：`aace-dev` 由 `1d49876c01` fast-forward 至 **`60a30cab18`**（交付提交，工作树 clean、分支已删）；SD-01/指南/复审在 `aace-dev`，报告/本归档/路线/Design 在 master。清理：专树 `~/.codex/worktrees/lang-1448/auto-lang` 53,636 文件 / 25,575,017,232 B / 0 链接（guard clean、无进程引用）与分支 `plan-1448-dev`、组目录已删（worktree remove 2.734s）；`~/autostack/plan-artifacts/plan-1448` 115,868 文件 / 3,147,349,469 B / 0 链接已删（1.222s），证据摘要折叠至本案 §9/报告/复审；`.retention/policy.json` 更新为 deleted。批量回归：`.last-batch-regression.json` 覆盖 1446；1448 非 10 倍数、M4 未签收，不触发 `cargo t all`。

## 10. 待澄清事项

无开工阻塞。若发现跨案共享源码或合同缺口，由本案负责人提交最小重放、首拒点、所需改动和影响，交对应模块负责人协同或由 Spark 另案修复。阻塞仅影响本案对应步骤及 1449，修复合入后原树同步重跑，1447 继续。
