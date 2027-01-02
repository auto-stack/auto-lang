---
plan_id: PLAN-1574
status: executing
feature_name: m10-frozen-values
author: [Codex]
created_at: 2027-01-01
updated_at: 2027-01-02
plan_revision: 1
priority: P1
milestone: v0.6-M10
depends_on: [PLAN-1539]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-service-boundary]
current_step: 2
total_steps: 5
---

# [PLAN-1574] M10 · 复合值冻结与 AAV 受限求值

## 0. 变更摘要

r1 · 沿用 1539 的准入，将 AAV 返回的嵌套记录冻结为可复核的编译期值，交给 1576。与 1575 分树准备，1570 冻结 M9 语义后，本案先于 1575 接共享驱动。

## 1. 目标

让真实 Auto 函数算出含 int、bool 的嵌套记录。执行帧和堆释放后，AAC 仍能按声明和字段次序读回相同的类型与值。拒绝越权、超限和悬空引用。

## 2. 架构方案

AAC 提供受检入口、预期类型和本次预算，宿主核权，严格模式 AAV 在释放值前冻结，AAC 复核后才交给内部调用者。维持既有标量入口。

## 3. 技术栈

Spark Linux ARM64，AAC、Auto AAV、SDK 与宿主授权登记。仅规划 auto-lang，显式启用 AACE，保持 RACE 默认、五份手写语法和双轨兼容。

## 4. 需求分析与背景调查

[总览](../specs/overview.md) · [Design 88](../design/88-v06-amp-comptime-and-generation.md#m10) · [M10 分案与依赖](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10) · [M9 语义交接](../design/42-semantic-metadata-inference-and-comptime.md#amp-m9-m10)。

[1514](../reports/plan-1514.md) 的 [AMP 重放](../../scripts/m8_b4_safety_amp_verify.py) 已有 `AR01/OK/i32:42` 对照。[静态展开](../../aac/semantics/ct_expand.at) 的结果与 [AAV 执行](../../aav/host/cte_exec.at) 要分开观察。[执行核心](../../aav/core/exec.at) 的 `exec_core_with_state` 经 `format_value` 交出结果文本，显示值无法证明类型归属及堆上记录在退出后可用。

[实例与求值](../specs/auto-ac/aac-instantiation-and-cte.md) 与 [宿主许可](../specs/auto-ac/aac-service-boundary.md) 是当前基面。T-01 核 1539 的实际受检闭包、派发和撤权路径，禁止由反射读者或脚本授予执行权。

## 5. 详细设计

1. 保留已有标量，首批复合值支持由 int、bool 递归组成的具名记录。按预期实例和已代换字段校验，按定义版本、声明和字段身份、字段顺序、标量标签、长度与格式版本确定性编码。拒绝多余、缺失、重复、错型、借用、外部句柄及环。不得编码堆地址、宿主对象或许可。
2. 在 `aac/semantics/cte/cte.at` 由受检结果确定值域和预算。在 `m8-aace-cli.rs` 走 1539 的许可消费和发布复核。只允许受检纯调用，未决依赖或效果不得派发。限定步数、调用深度、分配和冻结输出的节点、深度、字节数，同一请求嵌套调用累计用量，先检查再扩展，计数溢出按拒绝处理。
3. 在 AAV 仍拥有返回值时复制成有界、独立的内部表示。成功、拒绝、超限和取消均释放本轮帧、堆与暂存。AAC 对应当前请求复核类型、完整性和授权，失败丢弃整个候选，保留上一良品。沿用标量协议，旧读者拒绝未知格式，暂不公开复合值格式。

合入时回填 [M10 进度](../design/strategy/v06-m9-m13-delivery-roadmap.md#m10)和 Design 88 的实交边界，单列未验项。

### 规范增量

| delta_id | 操作 | 目标 | 变化与理由 | 验收 |
|---|---|---|---|---|
| SD-01 | modify | [docs/specs/auto-ac/aac-instantiation-and-cte.md](../specs/auto-ac/aac-instantiation-and-cte.md) | 由标量扩至有限嵌套记录，明确所有权、类型核对和资源上限，防止堆引用逸出 | AC-01、02 |
| SD-02 | modify | [docs/specs/auto-ac/aac-service-boundary.md](../specs/auto-ac/aac-service-boundary.md) | 将派发和使用时的授权复核覆盖复合值，防止过期结果被消费 | AC-03 |

## 6. 测试设计

以下为计划命令，实测进展见 §9。T-01 在专树按[共用制备约定](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)核定源版、依赖锁、前端、目标、工具及语料。每轮显式制备同源离线 SDK、CLI 和所需双模式 Gen1，绑定 `M7_C1_DIR`、`AAC1053_GEN1_DIR` 与本案绝对路径。专测拟新增于 `tests/m10/product/1574/`，`OUT` 每轮取 P 下新目录。制备和显式集成分列，新日常单例及包装含子进程与清理各 ≤10 秒。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m10/product/1574/replay.py --cli "$CLI" --sdk "$SDK" --out "$OUT"
python3 -B scripts/m8_b4_safety_amp_verify.py --run --replay-only --sdk "$SDK" --cli "$CLI" --out "$P/b4"
cargo test --offline --locked -p auto-host-runtime --lib service_authority
cargo t ace-aac-syntax ace-aac-gen1 ace-comptime ace-spark-av ace-av ace-facade
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation
```

记录输入、实际子进程、返回码、产物摘要、各阶段次数与耗时。零用例、缺观察或回退 RACE 不能通过。首败与重放分记，条件跳过单列。work 与独立 review 均核定向用例、受影响完整组及必要集成。

| 用例 | 输入、实际入口与独立判据 | 验收 |
|---|---|---|
| V-01 | 重放 1514 标量 42。另以泛型实例计算内层整数 40+2 与布尔比较，外层再含整数 0。核真实 ABC 派发，退出后由新进程解码并逐字段读回 42、true、0。改用负数使比较翻转，与手写预期及独立冷建对照。 | AC-01 |
| V-02 | 在实际冻结入口送同形异名记录、借用、句柄、环，在 AAC 接收端用错序、漏字段、0 替换 false、尾随内容、未知版本和截断载荷逐项变异。应在相应边界拒绝，无半值交付。合法嵌套仍通过。 | AC-01、02 |
| V-03 | 同一入口按实测用量设足额与少一单位，分别覆盖指令、分配和冻结输出，再试嵌套累计超限、超时和取消。区分执行耗尽与冻结拒绝，核真实释放、无新增发布及下一轮正常成功。 | AC-02 |
| V-04 | 无许可、撤权、间接外调和不可决效果进入实际准入。前置拒绝零派发，执行后撤权零新返回。沿 1514 的 `aav cte-eval "$ABC" - strict` 直测外调拒绝（退出 3，`cte.foreign-forbidden`），核真实宿主分派边界与允许的对照，不能只读 `EXTERNAL_CALLS` 文本。 | AC-03 |

## 7. 验收标准

- AC-01 work · V-01、02 证明标量兼容及复合值在退出后按原类型可用，错值被阻断。
- AC-02 work · V-02、03 覆盖预算边界与释放，失败后可继续执行。
- AC-03 work · V-04 证明仅在本次有效权限内执行和交付。
- AC-04 review · 停写后独立复核冻结提交、V-01～04、SD-01～02 与 AC-01～03，核对实跑、遗漏、回退和告警，定稿规范影响。
- AC-05 merge · 在最新共同候选复核 §6 适用固定组并集与集成，核周期批验是否到期，更新规范和交接记录，归档并核清理。

## 8. 执行步骤

获准实施且前置合入后，从 Spark 已提交主线建 `~/autostack/.wt/lang-1574/auto-lang` 与 `plan-1574-dev`。登记 `P=$HOME/autostack/plan-artifacts/plan-1574`、用途与在途状态，组内只读兄弟仓不建链接。主检出只做簿记。

- [x] T-01 work · 接 1539。核 1539 交件及 1514 标量基线，在 `tests/m10/product/1574/` 固定 V-01～04 输入、状态观测和预算单位。
  - [✅ 已完成] 2027-01-02 · `b7facaaf5d` · 已固定四种输入、预算单位和拒绝条件，离线检查 4/4。见 §9。
- [x] T-02 work · 接 T-01。在 `aav/core/exec.at` 与 `aav/host/cte_exec.at` 接入有界冻结和释放，跑 V-01～03 的执行器部分。
  - [✅ 已完成] 2027-01-02 · `774b5edf70` · AAV 有界冻结与退出核账。定向 18/18 并验证真实图和中断，见 §9。
- [ ] T-03 work · 接 T-02 及 1570 合入。同步最新主线后在 `aac/semantics/cte/`、驱动和显式 CLI 接入授权、载荷校验与复合读回。完成 replay.py，联跑 V-01～04 和 §6，交 1575 接线基面与 1576 值域。
- [ ] T-04 review · 接 T-03。独立重放 §6，按 AC-04 记录结论和复现依据。修复回原树，重核受影响项。
- [ ] T-05 merge · 接 T-04。按 AC-05 复验、合入、沉淀、归档，核材料去向和专树守卫后清理。

## 9. 复审记录

2027-01-01 · `stage: new` · PLAN-1574 r1 · `outcome: pass`（规划）。以 `abb849267f` 的 Design 86 §2.2～3 与 Design 88 §1～2 为起点。用户已确认规划方向，尚未实施或验收。`next: work` 待 r1 获准并核 §8 前置交件。

2027-01-02 · 用户确认 M9 收官与 M10 分案，PLAN-1574 r1 按 `9fcbd43757` 的 §5～8 实施。`stage: work` · 1539 已通过[第二轮复审](../reviews/plan-1539.md#round2)并于 `e7dfabd691` 合入，[1569](../reports/plan-1569.md) 的交付记录 `adb09a1704` 对应现行主线 `9c466fd572`。`git range-diff adb09a1704~8..adb09a1704 9c466fd572~8..9c466fd572` 八项全部等价，核 13 个涉及文件与开工基面零差异。`e7dfabd691` 与 `9c466fd572` 均为本案基面 `568d0bf1e2c5113238ee6949283148f8d8ed071d` 的祖先。

Spark Linux ARM64 在 `~/autostack/.wt/lang-1574/auto-lang` 建 `plan-1574-dev`，同组只读 `auto-parser@ff72b3c7535c`、`auto-down@ec81459e1beb` 均 detached，`Cargo.lock` Git 对象 `38819bc88e42`。组内无链接。`~/autostack/plan-artifacts/plan-1574` 已按在途登记，主检出未提交的代码未带入。T-01 与 1575 并行，T-03 待 1570 合入后同步。

**开工核验。** `aarch64-unknown-linux-gnu`，rustc / Cargo 1.100.1，Python 3.12.3。AAC 前端目录 `tests/aac-syntax/fixtures/aace-frontend/aac` 的 Git 树 `f5b2dfc52648`，`grammars/auto-source.at` 对象 `05a84d78f16f`。在专树指定本组 `AUTO_PARSER_DIR`、本树 `CARGO_TARGET_DIR`、本案 `AUTO_PLAN_ARTIFACTS` 和 `TMPDIR`，执行 `python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation`，1/1 退出 0，整命令 3.376297 秒，未另拆阶段。`ace-source-cte` 依赖边 40/40 一致，M8 隔离零违规。本轮不含 SDK 制备、产品执行或固定组。

**T-01 · 2027-01-02 · `plan-1574-dev@b7facaaf5d21e354b514790e4893a579f258b34e`。** 在 `tests/m10/product/1574/` 提交 `nested.at`、`fixtures.py`、`check_inputs.py`。核 1514 标量、循环和外调三个冻结样本与 1539 的字节对应。嵌套记录的预期为 `42/true/0` 和 `-38/false/0`，另设同形异名记录、间接副作用输入。原始 UTF-8 调用位置从源字节核定。严格区分布尔与整数，拒绝错序、缺失、重复以及撤权后错误交付。

**§10 核对。** [1539 宿主](../../crates/auto-lang-ace-host/examples/m8-aace-cli.rs) 的 `budget` 为许可消费次数，取消应使连接失效。核派发前、执行后发布前及命中返回前三处。AAV `fuel` 为指令步数，超过限额触发拒绝，足额与少一的输入须避开零值钳制。[执行器](../../aav/core/exec.at) 的堆统计区分存活、累计分配和累计释放次数，`LIVE_ALLOCS` 不能代替累计分配。现有 `format_value` 返回的记录文本不能还原带类型的值。T-02 要在释放本轮返回值前做有界冻结，并验证真实释放、累计预算和取消。T-03 再接实际授权和读回。

**专树验证。** Python 3.12.3，`-B`，外部暂存根见上。以下为最终提交复跑，新增 4 项全过，无排除，无编译制备或等待。共用启动与清理计入整令，未单独计量。只验证输入和断言，产品 V-01～04、AC-01～03 未验。

| `python3 -B tests/m10/product/1574/check_inputs.py` | 判据 | 耗时（秒） |
|---|---|---:|
| `test_v01_inputs` | 上游样本、原调用与变体区间 | 0.010533785 |
| `test_v02_readback` | 名义身份、标签与字段序 | 0.000063535 |
| `test_v03_limits` | 足额与少一 | 0.000019856 |
| `test_v04_rejection` | 撤权阶段、实际派发计数及无发布的断言反控 | 0.000020432 |
| 整命令，含发现 0.000043344 秒 | 4/4 | 0.077596 |

仅提供外部 `TMPDIR` 的变体也通过（4/4，0.072817070 秒）。`python3 -B tests/m9/product/1539/replay.py --self-test` 1/1，0.060315 秒。`scripts/test_m8_b4_safety_amp_verify.py` 12/12，0.081206572 秒。新增检查和包装均在 10 秒内。`next: work` T-02。

**T-02 启动 · 2027-01-02。** 用户确认两案持续并行推进至独立复审、修复、合入和归档。保持 1570 → 1574 → 1575 的共享接线与合入顺序。基于本树 `b7facaaf5d` 在 `target` 制备 `cargo build --jobs 2 --offline --locked -p ace-av --example prepare_m7_aav` 及 `cargo build --jobs 2 --offline --locked --profile runtime-dev -p ace-collections-runtime`（低优先级，CPU 3～5）。分别退出 0，117.571962 秒和 1.444597 秒。`prepare_m7_aav` SHA-256 `4c9d4bd6302883cabc96c7ee2a4c903b11c299b24c7b8f3c9aa9b694942a39ac`，`libace_collections_runtime.a` SHA-256 `334f78e996146e34f9fecbae0c3cfa005c02bf203b08cce4719592e245ecbd4e`。后续以修改后的源码在本案目录另行生成 AAV 并实测。制备日志位于本案 `$P/t02-dev-tools/`。以上为定向工具制备，包含既有依赖告警，需对照最终增量。未据此勾选 T-02 或验收项。

**T-02 · 2027-01-02 · `plan-1574-dev@774b5edf703d2e2ab1d364d098b41114c085c45c`。** V-01～03 的 AAV 部分已验。`exec_core_with_state` 在释放根返回槽前，按 ABC 类型和原始模块、记录、字段名复制值。内部 `record:1;` 用显式计长和类型标签区分布尔及整数。同一子对象可多次复制，活动祖先回边拒绝。只为受限求值增加累计预算和退出核账。执行器的单调时钟用于检查截止时间，受测 ABC 仍禁止平台派发。默认帧数、累计堆对象、值深、节点、输出字节、毫秒上界分别为 1024、1000000、32、4096、65536、300000。T-03 尚须由 AAC 对照本次受检实例、声明版本、许可与实际产物复验，不能以 ABC 名称自行授权。

**制备和纠正。** 同上组内环境，`CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=3 RUSTC_WRAPPER=`，`ACE_LINUX_ELF_LINKER` 取 `rustc --print sysroot` 下 `lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld`，`ACE_AAC_COLLECTIONS_LIB=$PWD/target/runtime-dev/libace_collections_runtime.a`。AAV r01～04 依次为列表字面语法（0.52 秒）、视图逸出（3.90 秒）、未授 `platform.clock`（4.26 秒）、取消路径移后再用（5.33 秒）。采用逐项读参、两处制备许可和按需复制，r05 起成功（11.57 秒）。首个运行探针缺泛型实例化（0.05 秒），接入 `instantiate_auto_program`。第二次原 T-01 的值记录显式 `move` 触发 `mir.ownership-required`（0.05 秒），换为按值 `capture<T>(item T)`，同步修正原文哈希和区间断言（原断言 319，实测 309，首败分别 0.08 和 0.10 秒）。新 `nested.at` SHA-256 `233cbc287750b80990a6d437b888498884d7d6833fb3e2158aeff34ffdcbee03`。早期故意以空串探测实际记录的失败（0.07 秒）不计通过。Rust AC 的 `m_src/t_rec_*` 和 [AAC 写入器](../../aac/mir/base_abc.at#L396) 的 `m/t<类型 lane>` 身份来源不同。[受检形状表](../../aac/hir/core_records.at#L318) 的第一项是类型 lane，第三项才是声明身份，随后为逐字段身份与类型。T-03 要按本次受检表映射核对，命中也需重验，不能将 lane 当作跨版本的声明身份。

| 定向制备与检查 | 结果 | 整令秒 |
|---|---|---:|
| `cargo build --offline --locked -p ace-av --example prepare_m7_aav` | dev 制备 | 3.88 |
| `target/debug/examples/prepare_m7_aav "$P/aav-r08"` | AAV SHA-256 `ec7b2b091f10d55a5002d7c1a0e8268f6d0a1be44212b94fd2cc796df630e78f` | 11.48 |
| 同工具 `"$P/aav-probe02" --freeze-probe` | 独立图探针 SHA-256 `25f44d7e9ff8c7b132737dd9e31ab81a7136b0397fdbb993d7db35c11f61951f` | 5.92 |
| `cargo test --offline --locked -p ace-av --test m7_aav_full_diff --no-run --message-format=json` | 取本目标 JSON 中的 executable 为 `EXE`，冷制备与最后增量分列 | 94.06 / 2.31 |
| `cargo check --offline --locked -p ace-av --example prepare_m7_aav --example prepare_m7_aa2r_closure_native --test m7_aav_full_diff` | 退出 0，12 条清单及 70 条未改库既有告警，变更处零新增。四个 Rust 文件 `rustfmt --edition 2021 --check` 及暂存 diff 检查通过 | 23.03 |

**定向验证。** 导出 `M7_AAV_BIN=$P/aav-r08/aav`。`"$EXE" --nocapture --test-threads=1` 的 `m7_aav_full_diff` 全部 18/18，未过滤，含旧标量、严格隔离、1537、1569，整令 2.09 秒。再以 `"$EXE" cte_frozen_1574::<名称> --exact --nocapture --test-threads=1` 逐案计时，加探针和语料整轮 1.225140 秒（发现 0.001621 秒）。启动、子进程和清理计入整令，未单拆。两轮不相加。日志 `$P/{run-r07.log,time-r08.log,r08-case-*.log,check-r08.log}`。

| 新增或修订用例 | 独立观察 | 秒，均通过 |
|---|---|---:|
| `cumulative_budgets_and_recovery` | 实测足额与少一逐项判错，零时间、取消、非法限额，随后恢复 | 0.293447312 |
| `freezes_nested_generic_after_frame_exit` | 通用函数从实际源码生成 ABC，精确比对 42/true/0、-38/false/0 及异名记录 | 0.168992322 |
| `interruptions_release_live_heap` | 活跃堆至少 2 项时超时、取消并验清理，后续正常返回 | 0.251505761 |
| `nominal_types_shape_and_shared_children` | 类型、形状、重复子对象及最小整数 | 0.399759517 |
| `"$P/aav-probe02/freeze-probe"` | 生产冻结函数检测实际回边、悬空、句柄、借用和深度，释放后副本独立。MN-COLL 分配/释放 341/341，live、bytes、invalid 均为 0 | 0.003956803 |
| `python3 -B tests/m10/product/1574/check_inputs.py` | 4/4，V-01～04 依次 0.001544290、0.000092771、0.000031153、0.000034577 秒 | 0.105763144 |

`stage: work`，`next: work` T-03。1570 的 `cb4ef47b74` 此时尚未合入。先备独立验收输入，合入后同步最新主线再改共享驱动。未验完整 AC-01～03、SDK、固定组及独立复审。

**2027-01-02 · 补充执行器验证及 T-03 输入准备，仍为 2/5。** `79c6912db2eff1eb6742d91b91eacb4eace69dcb` 新增 `aav_checks.py`。本树测试的真实降层入口和已制备的 rlib，经 `$P/tmp/compile-inputs.py` 产出三份 ABC，工具制备 1.505261 秒，生成 0.055113 秒。沿用 r08 AAV，`python3 -B tests/m10/product/1574/aav_checks.py --aav "$P/aav-r08/aav" --abc "$P/accept01/$name.abc" --entry d_sample --case "$name" --out "$P/accept02/$name"`。核三份 `observed.json`，各 11 次真实进程，均对照成功、足额、少一、超时、取消及恢复。整轮 0.542933 秒，未拆发现和清理。

| 名称 | 步数、峰帧、堆分配、深度、节点、字节 | 整令秒 |
|---|---|---:|
| positive | 18 / 2 / 3 / 3 / 5 / 179 | 0.1857635 |
| negative | 20 / 2 / 3 / 3 / 5 / 180 | 0.1763996 |
| nominal | 18 / 2 / 3 / 3 / 5 / 171 | 0.1807464 |

负例实物派生 13 份错序、漏项、重复、错标签、尾随、未知版本、截断、错归属、错长度、整数溢出、非法布尔、非规范整数、错字段数候选，待实际 AAC 接收端拒绝。

`4016ee31bdc2cdb74baba1b1cd8d56daa3ffdaae` 增加 `cte_frozen_1574::interrupts_in_progress_freeze_without_publishing_prefixes`。11 个共享记录完整展开 4095 个节点，分别在冻结中超时及取消，均核节点数大于 0 且小于 4095、无部分结果、分配与释放相等。下一次按完整字节逐一比对。增量制备未单独计时。`"$EXE" --exact cte_frozen_1574::interrupts_in_progress_freeze_without_publishing_prefixes --nocapture --test-threads=1` 1/1，0.941726752 秒。去掉过滤全跑 `m7_aav_full_diff` 19/19，2.862707108 秒，无跳过。计时来自 `$P/time-r09.log`。

**验收制备预查。** 在本案外部 `$P/t03-tools/` 保存分段制备命令。`bash -n` 和只读 `bash "$P/t03-tools/prepare.sh" r01 inspect` 通过，后者 0.05 秒。`python3 -B scripts/fixed-tests.py --select-only` 按 §6 原组名检查选择，未触发 Cargo 构建和运行。配置摘要 `505b712c725c671f3a59b0afb48b671bc5a9d4c4ae0434d10658844b08bcea5c`。双模式 Gen1 与三代认证分目录，认证目录写收据后不得添加兄弟文件。完整组还需单独制备 `AUTO_M7_CLOSURES_DIR` 和 `AUTO_PARSER_AUTO_NATIVE_BIN` 及清单。最终在最新候选核原组及各平台适用性，混合组不得将未执行部分计入 Spark 通过数。 选出 6 条 nextest 调用。另核 `M7_AAV_BIN`、`MN_LINUX_AV_RUNNER` 与触及的 AA2R 恢复路径。

**2027-01-02 · 接线前的顺序与副作用反控。** `acfc6830a80083da6a2ae8aa839930f2b82ff900` 单改内层两字段的声明顺序，调用位置、函数体、构参及源码总字节数保持原样。取实际返回值能区分新旧顺序，交换独立预期均被拒。T-03 缓存核对须跟随声明变化，不能只依赖实参和效果。

`python3 -B "$P/tmp/boundaries.py"` 调本树已制备的 `$P/accept01/compiler-inputs` 生成 ABC，再用 `$P/aav-r08/aav cte-eval "$ABC" - strict`，循环另传 2000。两份外调均用同一份输入再跑 `aav run "$ABC" -` 作有输出对照。对照输出仅来自允许路径。见 `$P/accept03/boundaries.log`。整段用例 0.619606 秒，外层进程 0.65 秒，清理未单计。语料 4/4 包装 0.082922 秒，发现 0.000042432 秒，V-01～04 分别 0.001755555、0.000065680、0.000019600、0.000019056 秒。仅测执行器，正式 1514、1539 与 SDK 重放另验。

| 输入 | ABC 制备秒 | 运行秒 | 结果 |
|---|---:|---:|---|
| 1514 标量 | 0.063836 | 0.003301 | 4 步，退出 0，`i32:42` |
| 1514 外调 | 0.047532 | 0.006739 | 2 步，退出 3，`cte.foreign-forbidden`，允许时输出 `forbidden` 并返回 42 |
| 1514 循环 | 0.048568 | 0.045368 | 2001 步，退出 2，`av.resource.instr-steps` |
| 间接外调 | 0.047566 | 0.017942 | 4 步，退出 3，允许时输出 `must-not-run` 并返回 42 |
| 字段声明换序 | 0.047594 | 0.165725 | 11 次，冻结顺序与声明一致 |

**2027-01-02 · V-04 未决与冲突输入，T-03 仍待同步。** 1570 第一轮复审（主线记录 `4c2148c1f9`）的 F-1570-02 指出转交事实冲突可能被漏报。`plan-1574-dev@d3eb6d8ee8ade37a87a7c44eae857de2aa1bc96e` 仅改本案测试。三版保留相同 `capture(value)` 调用区间 320..334，分别覆盖与本次调用无关的未知效果、实际参数经动态 `apply` 产生的未知效果、`Wrap<HostHandle>` 在线程间转交。前两版能生成 ABC 且直接求值相同，区别在是否允许本次执行。第三版转交位置 `w` 在 816..817。首次用旧 Rust AC 读 AACE 专有属性得到 `source.attribute-unknown`，不能作为亲和拒绝证据。

| 定向检查 | 结果 | 整令秒 |
|---|---|---:|
| `python3 -B tests/m10/product/1574/check_inputs.py` | 5/5，发现 0.000045568 秒，V-01、02、03、04 effect_scope、04 rejection 分别 0.010419732、0.000074288、0.000020592、0.000148096、0.000018128 秒 | 0.08 |
| `python3 -B "$P/tmp/controls-trace.py" transfer03` | 无关效果样本制备/执行 0.062144/0.023801 秒，24 步。动态样本 0.072223/0.025272 秒，27 步。冲突位置检查 0.000237 秒 | 0.26 |
| `python3 -B "$P/tmp/trace-children.py"` | 实际编译器和 AAV 两种子进程对照，观察 AAV 启动 0/1 次，分别 0.097663、0.038836 秒 | 0.17 |

计时含启动清理，未单独分拆，日志 `$P/transfer03/{input,trace,children}.log`。新增 `effect_controls.run` 供正式重放，在同一缓存中对照许可、真实派发、ABC 与发布，随后新进程重开比较值、文件清单及字节。该 SDK 路径仍需在 1570 修复合入后实跑，未记通过。

**2027-01-02 · V-04 泛型函数中的交接，仍为 2/5。** 1570 二轮复审（主线 `b058a6d064`）指出 F-1570-06 影响泛型函数展开时的线程亲和属性。`plan-1574-dev@be07ae372e27c5efc4841ea72db5f860c761b08d` 为原实参求值输入增加一个 `send_wrap<T>` 变体，仅把交接移入泛型函数。原调用 `capture(value)` 与源字节区间 320..334 保持不变。直接交接仍须指向原始 `w`，展开后的诊断须指向源文件内非空区间。共用拒绝、无派发、无新增发布及重开缓存恢复断言。

`python3 -B tests/m10/product/1574/check_inputs.py` 先在未加新语料时按预期缺少 `generic_conflict`（0.10 秒）。补齐后 5/5、无排除，整令 0.06 秒，发现 0.000044992 秒，V-01、02、03、04 effect_scope、04 rejection 分别 0.001942257、0.000065792、0.000018800、0.000266131、0.000017680 秒。启动及清理计入整令，日志 `$P/transfer04/input-final.log`。仅检查语料与断言，未启动 SDK。上游 `168e4dbc3f` 仅作静态对照，T-03 须按合入后的代码重验真实诊断和发布边界。

**2027-01-02 · 自举容量预查，T-03 仍待 1570 合入。** 1570 第四轮复审（§9 见主线 `33ff52fb9a`，复审记录 `90bba609a2`）确认上轮方法问题已修，四类局部绑定的转交遗漏 F-1570-08 仍须修复。复审记录中第四版 `f3005c7b0f` 的 Gen2 编译器入口 `s.abc` 为 8,384,993 字节，距 [8 MiB 上限](KNOWN-DEBT-AND-RISKS.md#L8230) 仅 3,615 字节。[编码器](../../aac/mir/base_abc.at#L1460) 计入位置表，[Auto 客户端](../../aac/host/bridge/client.at#L214)与 [Rust Bridge](../../crates/aac-bridge/src/protocol.rs#L344) 还须将 44 字节帧头和实际序列化元数据计入同一请求上限。若载荷恰为该版 ABC，元数据至多 3,571 字节。

上游第四版未合入，以上仅为风险提示。同步后先核实际基线，再对接入后的同源候选核 Gen2、Gen3 编译器及 Boot 两入口的产物长度和实际请求帧，保留首次失败与复验结果。沿用现有限额、位置映射及验收范围。

**2027-01-02 · T-02 补验原 AAC → AAV，仍为 2/5。** `plan-1574-dev@c2543a02bc9886bee9b06e0a12a6dd87cc544b53` 新增外层和内层等长改名、直接零指令额度、五种拒绝时的结果字段检查。`be07ae372e` 的测试判据只禁止 `value`，五种模拟拒绝均误收单独的 `result_val`、`result_tag`、`result_int`（`$P/limits01/before.log`）。已补逐项反控。宿主原有 `fuel` 最低为 1，直接调用 AAV 可传 0，实测第一次尝试即报 `av.resource.instr-steps`，步数 1，堆分配、冻结深度和节点均为 0，随后可恢复。

**独立工具。** `D=$P/aac-compat01`，外置 `$D/target` 已登记为可删除缓存。沿用本树未改的 AAC，`taskset -c 17,18 nice -n 12`，`CARGO_BUILD_JOBS=2 CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`。`cargo build --offline --locked -p ace-aac-syntax-conformance --bin prepare-native` 34.682 秒，`"$D/target/debug/prepare-native" "$D/native" semantic` 72.663 秒。清单 12、原依赖 59、临时生成 Rust 22383 条告警，生产构建另验。驱动 SHA-256 `daf4ae371b28e32e6f5ad717ab5fd8b3f89e29c7efe5ca76f6e0e6df2d84f0ed`。临时选择器链接首败 E0463（0.025 秒），补齐依赖路径后 0.306 秒。用 `ace_av_core::decode_abc` 从 main 唯一的无参记录调用找到 sample，不改写 ABC。

先在 `be07ae372e` 用 `python3 -B "$D/compat.py" run01`（1.420 秒）、`equal.py equal01`（0.733 秒）、`controls.py controls01`（1.390 秒）验 9 份输入。99 次边界调用及 18 次 main/sample。原输入内让两声明共存可区分 `m.t15` 和 `m.t16`，换包名或等长改名后分别编译，ABC 和值可相同。后续新增内层等长改名，复验如下，计次不与前轮相加。

| `python3 -B "$D/six.py" six01`，原 `AAC1047_HIR=mir`，严格模式 AAV | ABC 字节 | 执行步 / 冻结字节 | 秒 |
|---|---:|---:|---:|
| positive | 1078 | 17 / 121 | 0.329039 |
| negative | 1148 | 19 / 122 | 0.343859 |
| nominal | 1078 | 17 / 121 | 0.327779 |
| same_width，Snapshot → SnapTwin | 1078 | 17 / 121 | 0.327870 |
| inner_nominal，Detail → Inside | 1078 | 17 / 121 | 0.327646 |
| reordered | 1078 | 17 / 121 | 0.326884 |

`six.py` SHA-256 `8bdb24b5c919d8171d12b0cf58b4159153ca0db3544406cb424edcbf088ccd98`。整令 2.03 秒，6/6，共 72 次边界检查和 12 次 main/sample，峰帧 2、分配/释放 3/3、深 3、节点 5。换序改变冻结顺序。正例与两种等长改名的源文件各异，调用位置均为 309..323，三份 ABC **逐字节相同**（SHA-256 `aba0493e2ac93fa9e4720df973d36bbe9c418be720be4c6e9a6ccbb2848c29b8`），sample 均为 `m.t15` 嵌 `m.t14`，值也完全相同。T-03 需要按本次受检模块、声明版本和嵌套字段核验发布及重开的缓存，单靠 ABC 摘要、lane 或值无法判别。未运行 SDK，未判定产品缓存命中行为。

`python3 -B tests/m10/product/1574/check_inputs.py` 5/5，整令 0.07 秒，发现 0.000045520 秒，依次 0.010659235、0.000074144、0.000018639、0.000273617、0.000094624 秒。原 Rust AC 三份 `accept01` ABC 再跑 `aav_checks.py`（命令同前，输出改 `$P/limits01/$name`），positive/negative/nominal 各 12/12，整令 0.17/0.14/0.14 秒。退出均 0，无排除，启动和清理计入整令，记录在 `$P/limits01` 及 `$D/six01`。

**2027-01-02 · V-04 方法返回的实参，仍为 2/5。** 1570 第五轮独审（主线 `dd60de6ff1`）确认 F-1570-08 已闭合，第五版自举编译器 ABC 为 8,379,697 字节，裸余量 8,911 字节，合流后仍须复测。新发现 F-1570-09 涉及方法调用结果的转交判定。`plan-1574-dev@5c46372e57ae758fd749cd13f9f95175088497db` 增加 `method_conflict`。接收者 Factory 仅有 int，受线程限制的是 `get_h()` 返回的 HostHandle。保持 `capture(value)` 在原文 320..334，原四份输入字节不变。核 `sample → fetch_total → __sched_go`、实际方法依赖及返回类型。预期拒绝定位 `b.get_h()` 在 828..837，另验证误用展开后区间 839..848 时断言失败。

`D=$P/transfer-method01`，沿用 `$P/aac-compat01/native/aac1047-driver.exe`，`taskset -c 17,18 nice -n 12`。`python3 -B tests/m10/product/1574/check_inputs.py` 在未加语料时缺项退出 1（0.101 秒），补齐后 5/5（0.078 秒），发现 0.000037872 秒，五项依次 0.010213420、0.000056624、0.000015344、0.000240128、0.000090129 秒。`python3 -B "$D/probe.py" actual` 共 3.070 秒，facts/verify/mir 各退出 0，0.159526/1.984238/0.884186 秒，输入 SHA-256 `71eaf08b47269334f9bc59cd00d19758fb2101d40e6a2b2bafa6b7d41517b6b2`。原树旧 AAC 仍可产生 2547 字节 ABC，`check-baseline.py` 确认该结果无法通过新拒绝断言（0.023 秒）。无排除，清理计入整令。T-03 须在同步 1570 后用真实 SDK 验证拒绝、无许可签发、无派发、无发布及重开恢复。

**2027-01-02 · V-04 内置同名方法对照，仍为 2/5。** 1570 六轮复审（主线 `aaf60c4d44`）确认 F-1570-09 闭合，另发现 F-1570-10。第六版自举 ABC 为 8,386,336 字节，余量 2,272 字节，仅适用于该候选。原树 `5c46372e57` 沿用上轮原 AAC，在 `D=$P/transfer-method02` 执行 `taskset -c 17,18 nice -n 12 python3 -B "$D/compare.py" "$name"`。仅把方法声明和调用中的 `get_h` 等长替换为 `count`。两版调用实参均在 828..837，普通绑定分别指向声明的方法，返回 HostHandle。方法依赖摘要改变，但 2547 字节 ABC 逐字节相同（SHA-256 `1475ff920c1dc10e0405b35c7ea7d708c0a67b6fa354a96f25b84d2d2e888b9c`）。原版/改名版整令 3.078/3.077 秒，两版均完成 facts、verify、mir 三项，共 6 次退出 0，无排除。旧基面仍接受两版，仅核定输入。新 SDK 的真实拒绝仍待合入后核验。

**2027-01-02 · V-04 泛型模板自身的线程限制，仍为 2/5。** 1570 第十版候选 `5f99ecf1fb` 新增 `generic_affinity_mono_reject`，提交说明中自举 ABC 为 8,383,056 字节，裸余量 5,552 字节，未验合流后容量。`5c46372e57` 的本树语料将 `positive` 中的 `40 + 2` 替换为 `fetch_total() + 2` 来构建实参，令 `Wrap<T>` 仅含一个 `inner T`，取 T=int，单独切换模板上的 `#[attr(thread_affinity = "main")]`。两版 `capture(value)` 均为 320..334。受限版与去属性版的 `send_it<int>(w)` 依次在 653..668 与 619..634，转交的 w 在 585..586 与 551..552。旧 AAC 仅受限版有属性事实，两版均可普通编译，均有 `sample → fetch_total → send_it_i32 → __sched_go`，ABC 均为 2257 字节。两版 `checked-cte-admit` 都报 `cte.effect-not-pure`、`arg-construction-effects`。去掉属性仍有 go，不能凭效果拒绝证明受限模板已触发 `verify.thread-affinity`，T-03 需单核该诊断。

`OUT=$P/transfer-template01`，`DRIVER=$P/aac-compat01/native/aac1047-driver.exe`，按 restricted、plain 分别运行 `taskset -c 17,18 nice -n 12 timeout 8s python3 -B "$OUT/probe.py" "$case"`，整令 2.334/2.090 秒，facts、verify、mir 各 0.132222/1.554338/0.607444 和 0.126918/1.434432/0.487500 秒。沿用前缀运行 `timeout 4s python3 -B "$OUT/admit.py" "$case"`，整令 0.909/0.787 秒。8 次旧驱动调用均退出 0，无排除，启动和清理计入整令。未用新版 SDK 或 AAV。

## 10. 待澄清事项

T-01 由本案核对 1539 交件中预算单位、取消点和可沿用的值表示。仅内部兼容扩展，若需公开协议变更则先回 Design 88。
