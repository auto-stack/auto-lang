---
plan_id: PLAN-1533
status: archived
feature_name: m9-generic-parameter-ownership
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-31
plan_revision: 8
priority: P1
milestone: v0.6-M9
depends_on: [PLAN-1532]
supersedes_spec_components: [docs/specs/auto-ac/aac-instantiation-and-cte.md]
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-instantiation-and-cte, auto-ac/aac-complete-semantics]
current_step: 7
total_steps: 7
---

# [PLAN-1533] M9 · 泛型实例的记录形参所有权

## 0. 变更摘要

主线已有实例求解、具体函数生成和借用／拥有两种记录槽。[1528 §9](1528-m9-spark-instance-edits.md) 已把重复调用失败缩至一个只读形参。沿用其原文、编辑序列和两路 ABC 对照，修正逐形参判定，关闭 D-1528-01。

## 1. 目标

同一记录两次传给只读泛型函数，第二次仍读到原值。交替调用两个实例得到 42、43、42。显式移动、返回记录和写入字段保留各自的所有权语义，合法程序在纯 Auto AAV 与原生端结果一致。

## 2. 架构方案

在 AAC 生成具体函数时保留形参模式。从展开字节、重解析后的绑定追到受检 HIR、MIR、ABC，核对被调形参与主调实参。沿用现有执行器、类型表与实例键。

## 3. 技术栈

Spark Linux ARM64，Auto 语义模块，生成式前端，离线 AACE SDK，Python 3 标准库，Rust 固定组及 Spark 集成。

## 4. 需求分析与背景调查

- [总览](../specs/overview.md) · [Design 86 §2.1](../design/86-v06-typed-instances-and-task-lifetimes.md#m9-product) · [产品分工](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)。[1532](archive/1532-m85-final-closure-and-dual-track-signoff.md) 已签收 `v0.6-M8.5`（`8fa5460e5f`）。[实例规范](../specs/auto-ac/aac-instantiation-and-cte.md) §1、§4～5 已定义代换、实例键、重写和重解析。[所有权规范](../specs/auto-ac/aac-complete-semantics.md) §5 区分显式移动、普通记录和资源记录。
- [concrete_fn_text](../../aac/semantics/instances/instances_expand.at#L273) 按 `lane >= ty_record_base()` 给具名参数插入 `move`，原意是支持记录返回和字段写入。该范围还含枚举，未区分已有模式及用途。[HIR 调用](../../aac/hir/core_hir.at#L2048)与[形参](../../aac/hir/core_hir.at#L6123)读取 `r-move`，[MIR](../../aac/mir/lower_base.at#L1760) 分配普通或拥有槽，[ABC](../../aac/mir/base_abc.at#L1414) 写入签名。[AAV](../../aav/core/exec.at#L1467) 按两侧类型决定保留或清空主调槽。
- `f1279a9a8f` 记载 `plan-1528-dev` 专树实现 `ad2ea38388`、终审 `2d58ec9aa8`。从该实现提交读 `tests/m9/edits/{cases.json,model.py,replay.py}` 的七组输入、键关系和重开对照。旧包实测泛型为 Record、具体为 RecordView，重复调用分别第 12 步中止与返回 42。显式移动泛型报 `source.syntax`，是否重复插入待核。旧脚本绑定旧工具和故障，仅作基线，不读他案材料或改其期望。
- 用户已同意语言仓立项，执行待确认。本案独占 `aac/semantics/instances/` 的形参展开和新专测。与 1535（同步借用、驱动、HIR/MIR）、1537（AAV）并行。跨层缺口带原例和失败证据交对应负责人，先整合已验提交再复验，不并写对方文件。保留 RACE 默认、双轨及五份手写源码。

## 5. 详细设计

1. 改前复现最小泛型／具体、带／不带 `move`、一次／两次调用。专测读取 `run_instance_pass` 的 `inst_texts/inst_meta` 和同版前端重解析结果，按绑定核到实际 ABC。判明首次分歧，区分声明的 `move`、实参的 `.move` 和裸实参。
2. 修正 `concrete_fn_text`。显式模式只出现一次，普通只读参数保留视图。按绑定逐槽区分返回参数本身、返回只读字段、将参数存入记录和仅作方法接收者。保持合法值传递，禁止按类型一律移动、按函数统一改为视图或在 AAV 强行保留实参。保留局部遮蔽、非泛型记录参数及枚举语义。
3. 不改实例键和工作表格式。`verify` 入口的模板诊断交 1534，受检实例事实交 1538。合入后更新[产品分工](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-product)和[债务](KNOWN-DEBT-AND-RISKS.md) D-1528-01。
4. r2 等价修正（§9 联调记录）。按 V-03/04 必需的 CLI 原生实跑，补全现有桥接请求与 SDK 文本库链接。仅对已支持的记录与文本能力按实际声明转交，保留原桥校验、RACE 默认和 SDK 格式。追加 CLI 单测、桥接及宿主回归，核其它能力与错误输入仍拒绝。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | `docs/specs/auto-ac/aac-instantiation-and-cte.md` §1、§4 | 从仅描述具体化，补明原模式、只读记录视图、记录结果和字段消费的逐槽保持规则 | 避免实例化改变主调槽生命期 | AC-01、AC-02 |

沿用 `aac-complete-semantics.md` §5 的移动诊断。无新语法、ABI 或运行时协议。

## 6. 测试设计

以下均未执行。按[共同门禁](../design/strategy/v06-m9-m13-delivery-roadmap.md#m9-gates)从当前提交制备同级 `debug`、`release` Gen1 和静态候选 SDK，核工具、依赖锁、前端、父代及目标。`P=$HOME/autostack/plan-artifacts/plan-1533`。`CLI`、`SDK`、`AAC1053_GEN1_DIR` 均用本案绝对路径。T-02 新增专测，`OUT` 每轮取 P 下新目录。

```bash
python3 -B scripts/m8_sdk_package.py --validate-sdk "$SDK"
python3 -B tests/m9/product/1533/replay.py --cli "$CLI" --sdk "$SDK" --out "$OUT"
cargo t ace-aac-syntax ace-aac-gen1 ace-aac-bridge
cargo test --offline --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1
```

每工程用 `"$CLI" --ace-impl=auto --sdk-root "$SDK" --cache-dir "$CACHE"` 分别接 `run --project "$PROJ"` 和 `build --project "$PROJ" --out "$FRESH/app.elf" --verify-run`。核两次实际 `s.abc` 同字节、收据摘要及执行路径。另用 [AAC 工作表入口](../../tests/aac-gen1/examples/mir-hotspots/instances.py#L91)直读 `AAC1048_INSTANCES=1` 和 `AAC1048_WORKSHEET`。`check`、`emit-rust` 的实际阶段分记，旧 `pending-work` 不计通过。

| ID | 输入与判据 | 验收 |
|---|---|---|
| V-01 | 1528 最小例及八组对照。只读版重解析无移动，ABC 形参及首槽均为同记录的 RecordView，连续两次传同一主调槽，无重建，均得 42。显式模式恰一次，合法消费用拥有槽，不能在重解析报语法错。裸实参重复消费按 §10 处理。 | AC-01 |
| V-02 | [1364 原文](../../crates/auto-lang/test/cases/language/15_generics/record-templates.case.ad#L1043)保留末尾 LF。两实例三调用，首尾同键，孤立调用得 42、43，原文守卫得 42。只移位三处 +1、键不变。只改体返回 0，只改签名返回 42，各改对应版本及两个完整键。撤销 Beta 的 First 后 `resolve/source.instances-bound`，无新成功表、ABC、ELF 或执行。恢复与干净重算一致。无模板例得 42 且无实例表。 | AC-02 |
| V-03 | 同文件 1088 的 `local-generic-alias-explicit`、`generic-record-nested-from-parameter`、`generic-record-owner` 分别保住记录返回、字段存入和含 Str 的只读访问，均得 42。追加同一函数一槽读、一槽消费，换槽和局部同名后仍按原绑定。补只读借入经局部初始化、赋值和已有字段写回的正反例。核 [1088 文本和列表](../../crates/auto-lang/test/cases/language/15_generics/spec-methods.case.ad#L846) 得 4、42，[枚举拥有载荷](../../crates/auto-lang/test/cases/language/15_generics/spec-methods.case.ad#L2713)得 4。 | AC-01、AC-02 |
| V-04 | [1145 的 620/630](../../crates/auto-lang/test/cases/language/12_ownership/borrows-moves.case.ad#L4278) 纯数据记录显式 `.move` 均拒 `verify/mir.ownership-required`。[1346](../../crates/auto-lang/test/cases/language/07_collections/array-type-syntax.case.ad#L398) 资源记录一次合法得 2，转移后再读拒 `verify/mir.use-after-move`。加可等价实例化的泛型对照，错误在执行前拒绝。 | AC-01、AC-02 |
| V-05 | 用改前故障、错换首尾键、伪造视图槽或拒绝后沿用旧表验证断言灵敏度。重开与全新目录对照，不声称缓存命中。核无 RACE 回落，合法 AAV 零存活，原生结果独立核，清理计数按可见范围记录。 | AC-02、AC-03 |

固定组覆盖语义装配、Gen1 和原生桥准入。`M7_C1_DIR` 指向 P 下[同源三代认证收据](../../tests/aac-gen1/tests/m7_c1_three_gen_certification.rs#L92)所在目录，缺件或过期先显式制备。Windows 专用测试单列。新增日常单例及包装含子进程与清理各 ≤10 s，制备及显式集成另计。work 跑定向与受影响组，review 独立复验，merge 核冻结并集。§9 分列输入哈希、首败、修复、执行和排除数、准备／运行／清理时间及证据位置。

## 7. 验收标准

- AC-01 · work　V-01/03/04 确认首次分歧和逐槽模式，保住只读与真实消费两个方向，拒绝有准确阶段和码。
- AC-02 · work　V-02～05 在同源候选满足值、身份、资源及拒绝无产物要求。未完成的跨层必验项阻止转入独立复审。
- AC-03 · review　独立核冻结提交、V-01～05 原始产物和变异、SD-01、受影响组、告警及遗漏，确认 D-1528-01 关闭依据。
- AC-04 · merge　冻结并集和候选复验通过，实际合回、规范落地、交接及守卫清理均可核。

## 8. 执行步骤

确认后从最新已核 `master` 建 `~/autostack/.wt/lang-1533/auto-lang`，分支 `plan-1533-dev`，登记 P 的 owner、用途与在途状态。专树不建链接，主检出仅簿记。

- [x] T-01 work · 接 1532。核基面、1528 冻结输入和工具，按 §6 复现 V-01/02 的改前差异并核 §10，AC-01。
- [x] T-02 work · 接 T-01。在 `tests/m9/product/1533/` 新增 `replay.py` 及所需专测，贯通展开、重解析、工作表与实际 ABC，验证 V-01/05 能检错，AC-01/02。
- [x] T-03 work · 接 T-02。修正 `aac/semantics/instances/instances_expand.at` 的 `concrete_fn_text` 和必要的同目录判定，复验 V-01/03/04，AC-01。
- [x] T-04 work · 接 T-03。补齐 V-02/05 编辑、恢复、同源对照与跨层交接，核 D-1528-01，AC-02。
- [x] T-05 work · 接 T-04。实跑 §6 及共同门禁，提交并冻结，§9 记录逐项结果和限制，AC-01/02。
- [x] T-06 review · 接 T-05。停写，在原树独立复核 AC-03，核定规范影响与交接版本。
- [x] T-07 merge · 接 T-06。按共同门禁完成 AC-04，交 1534、1538，归档并经守卫清理专树和材料，核终态。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1533 r1 · `outcome: pass`（仅编制）。用户同意立项，`next: work` 待确认 §1～8。产品实施、验证和独立复审均未执行。

2026-12-30 · `stage: work` · r1（用户批准 `54d07862eb` §1～8）进入执行。基线 `54d07862eb`，`~/autostack/.wt/lang-1533/auto-lang` / `plan-1533-dev`。同组只读 Parser `ec94e23571`、Down `ec81459e1b`。材料和可删缓存 `~/autostack/plan-artifacts/plan-1533` 已登记。独立终审和合入门待执行。

**T-01 改前实测。** Spark aarch64，rustc 1.100.1，Cargo.lock SHA-256 `4b2c13cc23f5244fa4b8c0a67fb325b1fead0e404c27512b9e91932f10a3bdb9`。签收参照 `plan-1510/sdk-v1` 经 `scripts/m8_sdk_package.py --validate-sdk` 通过，清单 SHA-256 `ed24607fd9ba26e3808c8b1ee4abce67ee95211d36bc42c20461fe10d15ce447`。专树 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=10 RUSTC_WRAPPER= cargo --config 'profile.dev.package.sha2.opt-level=2' build --offline --locked -p auto-lang-ace-host --example m8-aace-cli` 退出 0，43.058 s，CLI SHA-256 `ac0f92542638a0face75adf7f70e10b5b372263a619674fbf9180e043160e83a`。原有 Rust 告警另核。

- V-01/02 · 从 `ad2ea38388` 读取冻结输入，用本案 `$P/baseline.py` 逐次对照 29 个程序的 run 与 build（人工探查总 15.178 s，单项最高 0.869064 s）。只读具体版两次 42，泛型两次 AAV 第 12 步失败，原文第 19 步失败，原生 42。测试探针初版选错编译入口，拒绝生成式前端。改用与 prepare-gen1 一致的组装后 dev 编译 2.824 s、A2R 制备 40.543 s、rustc 31.914 s。七次观测共 5.703 s，每项 0.195～3.041 s。裸形参展开为 `fn get_A(move a A)`，显式形参变成 `move move a A`，后者重解析即拒。1364 两实例均有误插。
- 与 1535 对照 `copy_record_parameter`、`plan_arg` 以及 data-resource-contract D-04。合法显式消费要求原文转移，普通只读形参保留借用，返回及写字段的普通可复制值由已绑定路径取得副本。1535 负责共享改动，整合前不能签收。CLI 对含资源的四个原生样本以 bridge.capability 拒绝。一次诊断性实验证明按实际 ABC 表交给原桥接、链接并执行可得 42/2/4/4（0.297 s），尚未证明 CLI build 通过。

**T-02/03 联调，T-04 待主线复验。** 在 `93c094d27a` 删除展开器合成的 move，原声明保留零或一次修饰。以本案 P 内独立制备的联调输入（临时叠加 1535 的 Git 版本 `0d45a1f994`，未读取其在途产物或合并分支）验证实际绑定和 ABC。pair01 首制备 68.750 s 的 PIE 因 PT_DYNAMIC 被 SDK 拒，静态重建 93.221 s 后通过。1088 早期 MIR CLONE 原生拒，换为按字段复制后的 pair02 制备 140.938 s。初次重放 5.501 s 因临时标量填充槽与两持久记录槽混比被拒，改核类型及两个原槽。v02 6.059 s 的诊断性对照暴露 8 个 CLI build 失败，独立桥接结果不作产品通过。

- 追至 `m8-aace-cli` 发给原生桥的能力表总为空且未链接 SDK 文本库。为完成 V-03/04 的原生入口，`a3735e3e69` 在原 CLI 仅按 ABC 表转交已有 text/aggregates 声明，文本库须登记在已验 SDK。未增加新能力或改协议，删除临时旁路。专树 CLI 重建 8.790 s，示例测试 2/2（含编译 40.861 s），`rustfmt --check` 和模块隔离（2.862 s）通过。新目录 cli-fix-01 重放 43/43（31 条正例直接走 CLI，12 条拒例，含子进程 6.041619 s、总 6.103 s），含四种断言反控。此为联合输入结果，待 1535 合回按真实主线重建。

**补核默认入口。** 候选 `a3735e3e69` 在新目录省略实现选项，对不存在 SDK 运行 check，0.112 s 退出 0。origin=default_omitted，RACE 1、AACE 0、SDK 未探测。

### 首波联合候选 · 两案分别验收

1535 单独应用绑定检查时，1533 尚未修复的泛型展开会给 1088 的 `identity<IntBox>(v)` 误加 move，导致固定组原文被拒。不能让 1535 先以 1088 失败的状态合入，也不能放松显式移动规则。保持第一波顺序与独立专树，两案在已签收的 1537 主线上以同一产品源码验收，分别制备、复审，须两者均通过才一次快进。后续仍以各自的前置独审及主线交付为准。

- `master@28cc4acaee`，1535 的 `18e1751adb` 等价重放到 `48f2b6f0ec`，再叠加 1533 的 `93c094d27a` → `e5946ff7c9`、`a3735e3e69` → `d53e7bc8d884787b946f26316d35f51ff9090870`。9 + 2 项 range-diff 全等，分段核二进制补丁逐字节未变。两树同版、缓存和 SDK 各自独立，未取用另一案的临时文件。
- 两树再同步 `e0aca3a19ffa19bf4c265d8c4d051a31bcaf00f2`，仅加 1535 两个资源用例的 CLI 原生验证并核与 B4 同一 ABC。三代制备的源码、锁和工具输入相同。

**联合验收一。** 本树同级双模式 `pair04/{debug,release}` 冷备 42.734/78.567 s。各树分别用本案工具制备，CLI SHA-256 `31257a9d33f1713406aa4bcf765657198f4d2876952d349a1b2141f26be8fbe9`、AAV `960613f0b71a5041a8e2bee0435e3af893e661f3bb2da8e975b599847dba0136` 与 1535 一致。CLI 和 AAV 制备器构建 7.548 s、AAV 制备 10.420 s，CLI 单测 2/2 总 4.862 s，模块及隔离 3.809 s。显式探针构建 3.116 s、Auto 闭包 41.178 s、rustc 30.613 s。debug SDK 组包 0.664 s、校验 0.134 s，joint-01-replay 43/43，5.228289 s，整命令 5.314 s。此次已核展开前绑定和重解析形参 AST，后者的绑定表仍需直接观测。

**T-04 · 同源交接。** `f893d237ecf510202eb664220e62711fa83dc8b4` 仅补测试。探针在真实 bind_source 成功处记录 uses，核重解析原文和 AST 一致，逐形参追到声明，mixed-shadow 同名局部另核。五个反控含交换同名绑定的目标。1535 树同步同一提交，产品代码和自举输入相对 `d53e7bc8d8` 不变。更新探针 cargo 构建、生成、rustc 编译 3.024/41.287/30.563 s，`$P/trace05/trace/probe` SHA-256 `43da28a0a0ec787feaba4a00e54b60926e463e3026a261bd1b2525652df6bbdf`。debug 重放 43/43 及五反控，总 5.011 s。

- 自举 `$P/v4/m7-c1`，Gen1 release 105.97 s，Gen2 Compiler/Boot 289.86/297.21 s。新制备的静态 Gen2 SHA-256 `b4685fdcda9083350b7a39569c828f71bae3bf2ee56cb1fed800963dfff94260` 与 1535 同字节。SDK `$P/gen2-04/sdk` 组装/校验 0.526/0.119 s，清单 SHA-256 `4fe912a2f8b73b9429ed1213ea878f01ffb4a36483543b1b74c19343489d863c`。用新探针及此 SDK，43/43（31 CLI、12 拒绝）和五反控，4.638397 s，整命令 4.716 s。D-1528-01 保留至合入。

**联合验收三。** M7 六闭包制备 138.519 s，Spark Gen1 编译 46.55 s，5/5 运行 7.86 s，总 54.456 s。三组 `final04-prep` 11.892 s。

- 宿主 `syntax04-prep` 33.420 s 退出 2，固定入口在 `scripts/test-governance/toolchains.json` 要求 Windows `.lib`。按 PLAN-1394 平台分工，取此次 `ace-facade` 的第 2 号 nextest 归档和原筛选式，指定实际 `target/runtime-dev/libace_collections_runtime.a`。`facade04` 16.656 s 退出 100，137/142，原跳过 5。四个 `p982_sys_text_entry` 缺 Win32 通路，一个 `p982_python_driver` 缺命令 `python`。将系统 Python 3 的真实二进制复制到本案临时 PATH 并逐字节核准，只排除上述 Win32 二进制。`facade05` 51 个二进制，138/138，含 Python 0.155 s，nextest 10.760 s，总 16.507 s。原跳过 5 与 Win32 4 均未计通过。
- `rustfmt --edition 2021 --check` 核 CLI 与追踪例，Python 逐件编译，`git -c core.whitespace=cr-at-eol diff --check 28cc4acaee HEAD` 通过。`core_hir.at` 与 `lower_base.at` 沿用原 CRLF。构建日志未见两处手写 Rust 文件的告警。`trace05` 生成 Rust 的 21537 项告警含 83 项可变静态引用，均在既有 `a2x_runtime.rs`，其余为生成代码命名、括号、未使用项等。
- **撤回候选。** 1535 补查复现混合借用、隐式转移两个缺陷，另核 CLI 在拒绝能力表时会提前计一次桥接。未进 T-06。主动终止本案 `v4` 旧候选 Gen3（SIGTERM，896.07 s），不计三代通过。新候选全套重制。

**T-05 续测。** `d2ea52ea9362165ccd8ab805b7f0c4272628b388` 仅在 SDK 桥工作进程启动成功后计数。新增能力表拒绝与启动失败的收据负控，另以实际存在而未在清单登记的文本库调用链接准入。`cli-06-test` 示例单测 4/4，执行 <0.01 s，总 4.084 s。两树同步 `4575a6bcc96d7a1512c47d2a24a385540242932e`。

**T-05 · 联合候选 v5。** 产品 `4575a6bcc96d7a1512c47d2a24a385540242932e`，两专树同步到 `d8fd1e8a18f668c6579369128f2268ce5d5d0545`，其间仅改 1535 测试调度。两树各自构建，CLI SHA-256 `8e6820ca49153083e5f2b02731b9005837ad9cdf7a308151eba6dde8413a26a5`，AAV `960613f0b71a5041a8e2bee0435e3af893e661f3bb2da8e975b599847dba0136`。新三代目录 `$P/v5/m7-c1`，静态 Gen2 编译器 `f519423abb81a4079b6cce94a83e54074a0b87ee119b39f374fcad905fccd708`、Boot `56157fcf3bcb2c5fc2ae2a1ed734f1151c26ba7c32167782bc1b8dd54c20b5dd` 两树相同。默认省略实现选项使用不存在的 SDK，RACE 1，AACE、project.rs 均 0，未探 SDK。

- CLI 编译、AAV 制备 6.622/10.794 s，单测 4/4 总 0.312 s、隔离 3.048 s。默认入口 0.085 s。探针 `$P/trace06/trace/probe` 构建 / 闭包 / rustc 3.442/41.575/27.973 s，SHA-256 `316ef2387072290f998b3bc8759cdd32059c3a8056bf19663746ae5944752010`，生成 Rust 警告 21539 条。rustfmt 和保留 CRLF 的差异检查通过。
- 同级 `pair05` debug / release 冷备 32.999/74.022 s，debug SDK 组包、校验 0.564/0.120 s，重放 43/43 + 5 反控 5.105051 s，总 5.168 s。三代 Gen1 101.76 s，Gen2 Compiler/Boot 284.80/294.32 s。`$P/gen2-05/sdk` 组包、校验 0.528/0.128 s，清单 SHA-256 `81c68a7ee50e9d2091443b4fc60e18d09c9acf12bb29458197216bd3aea75f23`，同探针复验 43/43（31 CLI、12 拒绝）及五反控 4.740097 s，总 4.801 s。

**T-05 · 覆盖边界。** Gen2 独立目录中 `clean/plain` 的 check、emit-rust 均 0。`modes/generic-unmarked-2`、`clean/base`、`clean/missing` 的 check 均退出 1（semantic / aac.pending-work/1），emit-rust 均退出 3（aace.hir/not-verified）。未将这六次计为支持，交 1534、1538、1539。缺约束在实例求解及 run/build 端的原判据仍独立验证。

- 六个 M7 闭包冷制备 121.99 s，总 125.230 s。Spark `spark_gen1` 编译 4.59 s、执行 5/5 7.79 s，总 12.434 s。三组 `final05-prep` 14.418 s。候选 CLI 的计数改动只在 example，`ace-facade` 的两个库及测试输入与 `facade05` 无变化。宿主入口、CLI 示例和 SDK 测试分列。

**v5 自举与首败。** Gen3 编译器 1360.42 s、Boot 1413.24 s，Gen2/3 的两个 ELF 及各自 ABC 逐字节相同。分代迁移探针 12/12。Gen1 CL 250.43 s，运行 246.513448 s。

- 对照已签收的 PLAN-1509 `cl-full/gen1-cl-rows.jsonl` 核 821/821 原序。752 实跑，复用 0。PASS 从 646 降至 644，named_gap 从 102 升至 104。原有四 FAIL 均为 1084（wrong-object-value-type、missing-object-key、nil-arithmetic-script、null-boxed-callee），另 69 项无配对 AV。1346 move-then-read-rejected、1086 use-after-move、1145 move-transfer-value 及 repeat-move-keeps-source-live 的阶段由 mir 前移到 verify，未改判据或状态。1089 的 borrow-mut-prefix 与 branch-forwarded-iterator 由通过改为编译拒绝。两树均在确认该回归后主动撤回 Gen2/3 语料重放（SIGTERM），固定组未执行，不签收 v5。

**v6 候选。** 1535 `65c4830855d2ffc4973806a750a04d6258322484` 修复生成器，`f1a3f17ea494a06a4da2cdf6793aa9aa151d12b0` 增加针对 1089 的六个回归样本。两树再同步，前后仅有 1535 的脚本测试差异。新开独立 `$P/v6/m7-c1`，同源 Gen1 97.26 s。

**T-05 · v6 复核。** 冻结 `f1a3f17ea494a06a4da2cdf6793aa9aa151d12b0`。与 v5 相比，CLI、AAV 摘要和默认 RACE 计数一致。三代用 v6 新根。两专树的 Gen2 编译器 SHA-256 都是 `2c5a791924200e97ddf41e886f69211332f453416891b3068355964ac45b5643`。

- `pair06` CLI / AAV / CLI 单测 4/4 / 隔离 0.382/10.453/0.275/3.745 s，默认入口 0.086 s。新 `trace07/trace/probe` 三阶段 2.964/41.026/26.762 s，摘要 `4f77a941a41829b475129899059479e6e43ec996d47642eb003bc9f169c5aacb`，生成 Rust 告警数同 v5。debug/release 冷备 33.306/67.662 s，debug SDK 组包/校验 0.539/0.111 s，重放总 5.102 s。
- 第二代编译器和 Boot 283.81/294.56 s。`$P/gen2-06/sdk` 组包和校验 0.519/0.125 s，清单 SHA-256 `808eb86c831a7ca34a383bee21f099ec6625a68f66ce1fbc172e924593c6c975`，重放总 4.788 s。两包各 43/43 + 五反控，Gen2 的 31 组 CLI AAV/原生、12 组拒绝以及 check/emit-rust 的支持边界与 v5 一致。M7 六闭包 123.960 s，Spark 编译 4.42 s、5/5 7.80 s，总 12.264 s，`final06-prep` 三组 13.540 s。

**T-05 完成。** Gen3 编译器/Boot 1347.83/1394.21 s，CL 三代 246.468437/341.799194/341.558150 s，制备总 2680.107 s，`m7-c1-receipt.json` SHA-256 `815c0e75af98f9081d22ff04bb18064f7f6eddcaf442f2b6523b20349dead691`。两份 ELF 和对应 ABC 分别 `cmp` Gen2/3 相同，Boot ELF SHA-256 `8b3f9f67f2d3974804865b58242b4edeb39fa235abb172a378c2210db02ca577`，Compiler/Boot ABC 分别为 `8d59d709626a206abf44e44259c8818aa14c89d211e5196d85b0497c545509f2`、`d14b93f0853d2b2ba96d34e0fb1423ad73c3b5d33443d35c05c86c9b661c65ac`。迁移 12/12。每代 821 行，752 实跑，0 复用，646 PASS、4 既有 FAIL（1084）、102 named_gap、69 无配对，三代 14 字段逐行同一。与 1509 相比只有前述四处阶段 mir → verify，1089 两处恢复 PASS。AMP 57、宏 26、1338 合计 21。Spark 142 请求中 8 源拒、133 返回、1 观察拒绝，含宽退出。已核顶层收据及 frontend、三代行表汇总、AMP 收据摘要。Gen1 日常组的 13 个原忽略为 Windows PE 11、显式 Spark 链接 1 和需已准入镜像的 gen-next 探针 1。排除项未计通过。

- `cargo t ace-aac-syntax ace-aac-gen1 ace-aac-bridge` 以 final06 的 prepared.json 执行。列出 123、实跑 110、通过 110。各组 13/84/13，墙钟 2.600/15.534/1.135 s，nextest 1.693/11.001/0.189 s，驱动 19.303 s，整命令 19.809 s。驱动未单列清理时间。冻结后进入独审。

**r3 T-06 第一轮独审未通过。** `2cd6ac8c49` [独审报告](../reviews/plan-1533.md) 的 F-01 复现普通记录局部初始化、赋值及写入已有字段后原生拒绝，资源记录可经局部错误转交。重开 T-02～05，r4 通过 1535 共享 HIR 物化位置修复并补同版用例，复审通过前不交接。

### r4 首轮复审修复及联合重验

**T-02～04。** 以 1535 修复的共享 HIR 转存路径重验 F-01。原树补 `5ead387271`，同步后为 `a9214f4135`，复审记录由 `2cd6ac8c49` 等价移至 `89b1aaa189`。range-diff 及前后二进制差异一致。原五条反控不变，增六项普通记录、五项资源记录拒绝及显式移动后局部返回。普通记录核原形参视图、原槽及双端 42。资源记录拒绝指向实例展开后转存右侧的 x，不发布 ABC 或 ELF。显式移交后可通过局部返回 42。

**联合候选 v7 首败、v8 修复。** v7 两份独立制备都有 Gen1，Gen2 均报 `resource.source`，未产出 ABC。1533/1535 Gen1 100.20/98.65 秒，Gen2 编译 39.29/39.26 秒，整命令 158.066/148.138 秒，均退出 1。1533 启动前两次占用检查退出 72，确认 PID 3494997 仅为 1540 的独立制备，路径、缓存分离，错开重编译，未触碰其他任务，未执行 1520。单模块上限 524288 B，`core_hir.at` 524740 B，超 452 B。1535 在 `38bd8c2bd569cbf3fbf30f83694e11cf52da918b` 将表达式构造、记录转存与参数判断分到同目录的 core_ops、core_records，迁移函数体原样，原模块 521265 B，限制不变。依赖与 M8 隔离 2.978 秒，违例 0。1533 快进到相同提交。在各自的 `$P/v8/m7-c1`、`$P/pair07`、`$P/gen2-07` 重新制备，沿用 v6 命令和依赖，按新目录逐项重跑。两树 Gen2 编译器 SHA-256 均为 `4aa260a51149ebd12143315dc5e1b619873eec802b4e682bffc4f40ba19a8fe2`，桥及开发运行库各自制备，清单独立签验。

- v8 Gen1 93.87 秒，Gen2 编译/Boot 285.60/297.96 秒。pair07 的 CLI、AAV、CLI 单测、依赖分别 0.412/10.359/0.272/3.755 秒，trace08 观察器构建、制备和编译 3.002/41.195/27.152 秒。冷建 debug/release 36.470/70.485 秒，debug 组包/验证 0.541/0.122 秒，Gen2 0.534/0.128 秒。默认入口 0.085 秒仍为 RACE。
- `joint-08-replay` 与 `g2-07-replay` 各 55 项及 5 个反控通过，准备 0.174/0.178 秒，发现均 0.0006 秒，最慢 mixed-shadow 2.481/2.703 秒，内计 6.341/6.808 秒，整命令 6.416/6.882 秒。均退出 0。已知泛型约束及未标记推断边界维持上轮判据。

**v8 固定点与语料首败。** 两树 Gen2 与 Gen3 的编译器、Boot ELF 及两份 ABC 均逐字节相同，重定位探针各 12/12，三代各 821 行、752 实跑、无复用，均为 644 PASS、4 既有 FAIL、104 named_gap、69 未配对。两个原通过样本退化为 `verify.ownership-required`。M8 有序语料校验拒绝 `f200b5f6d0af10c805433c0e9dcece2e69ca23475461d32645c00e9d240dea54`，两命令均退出 1。因此未跑对应固定组，不以固定点或定向通过代替。未改样本、期望、基线、适用项。
- 1533 `trace08` 重放原文 `legacy.99_plan231.001_nested_mutfn` 与 `002_direct_drain`，分别在 918..918、833..833 拒绝（观察器两例合计 14.847 秒）。这两处是生成的接收者写回插入点。新检查把从返回记录取回持有资源的接收者视为复制资源字段。1535 在 `8cc8453210` 改用单元素列表显式交回持有资源的记录，保留对借入记录子字段的拒绝。测试补取用/丢弃方法返回值、源名称冲突及单个 mut 参数带返回。未特判生成名称。
- 两树同步到当时最新主线 `97e1ca695d3bb01e83508efe312e4dfb2656b84f`，相对 28cc4acaee 的非文档变化仅为 1541 新增 AA2C 七文件。变基前后 30 提交 range-diff 均等价，全量二进制差异相同。v9 冻结 `c0dbf4aa8d3cbea9c222e4256b56d1b2b3dbf220`。
- 本树 v8 Gen3 编译/Boot 1375.18/1420.68 秒，CL 内计 256.886/354.952/354.240 秒，总制备 2610.833 秒。6 个 M7 闭包 122.47 秒，总 126.323 秒。启动 Spark 测试前 1540 构建占用，检查退出 72，错开后编译 5.83、运行 5/5 8.10、总 13.981 秒。final07-prep 15.372 秒。

**2026-12-31 · 冻结 v10。** 1535 的 v9 在制备 Gen1 release 时失败（30.36 秒，整命令 48.782 秒，退出 1）。对保留的 generated-compile/main.rs 执行 `rustc --edition=2021 --emit=metadata` 重现 E0308（22.008 秒，退出 1）。generated.rs:134966 要求 A2xStr，返回了借入的 &str。源函数 writeback_type 显式克隆类型文本，未改生成物或放宽检验。两案同一基面 `97e1ca695d3bb01e83508efe312e4dfb2656b84f`，候选 `e62a11a4807b37ee246a5a6b1359ed755ccbf8f9`，核对各自 `$P/v10/m7-c1`、`pair08`、`gen2-08`、`joint-09`、`g2-08`、`m7-closures-08`、`final08`。两树 Gen2 编译器 SHA-256 `c90e526f511d76e77802173f46ae26a24969ddee4db125760b0b09e53520f5d2`。实跑命令与 v6 相同，路径按本段替换。下述秒数按实际分段记，整命令含启动与写盘。
- Gen1 99.02，Gen2 编译/Boot 287.52/296.50。CLI、AAV、CLI 测试 4/4、隔离 0.405/10.561/0.284/3.886。trace09 构建/制备/编译 3.240/41.359/26.439。debug/release 冷建 36.493/70.085。debug 与 Gen2 组包/验证 0.546/0.110 和 0.517/0.115。RACE 默认检查 0.082。
- debug 和 Gen2 各 55 例、5 反控。内计 6.448/6.008，准备 0.170/0.176，发现 0.0006/0.0006，最慢 mixed-shadow 2.656/2.464，总 6.538/6.082。六个 M7 闭包 119.43，总 123.639。Spark 编译 4.62、5/5 运行 7.72，总 12.384。final08-prep 14.008。均退出 0。

**T-05 · v10 认证。** 冻结联合提交 `f46de70b785664ddb8a081b2e6fdd898caeb49e9`，相对 e62a11a480 仅为 1535 的 M4 独立测试夹具补四行实模块输入，不涉及编译器源码、依赖、语料、SDK、1533 所选测试或自举。上述输入相同的收据沿用。两树均核 `cmp` Gen2/3 编译器、Boot ELF 及两份 ABC，逐字节一致，分代迁移探针各 12/12。三代每代 821 行原顺序，实跑 752、复用 0，14 个字段跨代一致。646 PASS（含两条 SSE 及 1089 两条生成器正例），4 个既有 1084 FAIL，102 named_gap、69 无配对，均不补绿。与 1509 相同输入的 821 行仅 1346、1086 和两条 1145 的移动诊断阶段从 mir 提前至 verify。AMP 57/26，1338 的 AV、原生和宿主分别 8/7/6，Spark 142 次、源拒绝 8、实际返回 133、观察拒绝 1、宽退出 1。
- Gen3 编译/Boot 1348.98/1392.46 秒。三代 CL 内计 246.003/342.594/343.138 秒。C1 总 2597.607 秒，收据 SHA-256 `91fa5dbb5473ed7e10a86f924a1037c28a3718d1682a6c79fe36736c71d3790c`。final08-run 的三组列 123、执行并通过 110，Gen1 原忽略 13 与 v6 相同。按语法、Gen1、桥顺序，组墙钟 2.736/15.736/1.130 秒，nextest 1.684/11.058/0.188 秒，驱动 19.643 秒，总 20.155 秒。清理未另计，C1 与固定组退出均 0。

**2026-12-31 · r4 T-06 第二轮独审未通过。** `07b0e9d7fb` [独审结论](../reviews/plan-1533.md) 复验 `f46de70b78`。首轮修复按局部、赋值和字段逐例验证，遗漏变体载荷也是拥有位置。普通记录传给 Some、Ok、具名枚举后 AAV 正常，原生拒绝。含资源记录仍可随变体逃逸。

### r5 第二轮复审修复

保留 T-01 与前两轮全部记录。重开 T-02～05，T-06 独立重审。共享 HIR 修复归 1535，1533 验收具体与泛型、普通与资源、借入与显式移交，覆盖直接返回及中间封装。1535 将表达式写回放回求值点，核正序、换序、短路、循环及异常，查询验至改写后。两树同一修复版重建并分别复验。原门槛与预研四树不变。

- **T-02 · F-02 变体。** 1533 专测提交 `c6117aecb3` 在 §6 的 replay.py 另加 `--variants` 和独立输出目录。44 项含第二轮 22 份失败原文和 6 份复制、移交正控，增补直接返回、转交、括号、显式视图、字段和具体 Result Err。旧 Gen2-08 正确判红 6.786 s，默认重放 55 项和 5 反控 5.684 s。it17 调试 SDK 的 26 份合法 ABC 在 AAV、原生均为 42，18 项精确拒绝无产物。CLI 与解码共 2.597 s，单项最大 0.497297 s。旧追踪器仅作初筛 0.037 s，同源追踪器待冻结实测。泛型 `Result<int,A>` 直接标注的 Err 仍在 type.unresolved，不计通过。
- **相邻对照。** `$P/variants-r5/sdk-{1510,it17}` 各 8 份，3.657/4.260 s，1510 原包校验 0.112 s。无函数调用的局部记录嵌套后读原槽在两版同 ABC 分歧，另记 [D-1533-01](KNOWN-DEBT-AND-RISKS.md)。

- **T-03/04。** 既有泛型模式与编辑恢复继续保留，共享层交付见 1535 的 `2031a095d4`，整合前候选 `11eaabae0e`。普通记录及借入资源按封装时的真实载荷核，显式转移沿用声明模式。T-05 联合重验尚未签收。

**T-05 · v11 产品与集成。** 两树以 `7dbd22d6c61de9438ef3434edb32ab2873e5790f` 为基面，37 提交 range-diff、全索引二进制补丁逐字一致，含 AA2C 至 1545。审查基准 `0e106df3563c0ca53460045f04d968ab8d63e4bb`。各自在 `$P/pair09` 制备 debug/release，在 `$P/gen2-09` 独立装包校验，Gen2 编译器 SHA-256 `c6401d95f3f3d70cf25b220eae40ff02e056a2df591ba1f4abacf56d3eb76ac5`。CLI 4/4，依赖检查和默认 RACE（1/0、未探测 SDK）通过。Rustfmt CLI 与追踪器、五份 Python 语法、CRLF 差异检查通过。

- Gen1 发布版 98.97 s，Gen2 编译器及 Boot 285.78/296.93 s。追踪器 trace10 构建、制备及编译 2.912/41.399/30.303 s。独立两模式 38.768/71.261 s。两份清单 SHA-256 `7137c872943ea0e4d61c0e00d7c8367980df474ce72f73e141f3849617f8c16c` / `2850dc934855d755483407e2d3514d0a83dbf5534445fb38696cdffb8489cf6b`。各 55 项 + 5 反控（6.679/6.074 s），各 44 变体（7.544/7.411 s）。M7 闭包 123.201 s，Spark 5/5，内测 7.85 s、整命令 12.447 s。固定三组制备 13.444 s。

**2026-12-31 · T-05 冻结 `0e106df3563c0ca53460045f04d968ab8d63e4bb`。** 三代制备整命令 2621.603 s，Gen3 编译器和 Boot 1365.65/1413.30 s。收据 `$P/v11/m7-c1/m7-c1-receipt.json` SHA-256 `b5fbb581fdce85b57dac39e6856efe21d4369c64a2b05eeed07594fe204fde22`。每代 821 行、14 字段一致，752 实跑、复用 0，646 通过、102 具名缺口、1084 既有 4 失败，另 69 未配对。对 1509 只有 1346、1086、1145 两项共四条诊断从 mir 提前至 verify。12 个探针、AMP 57+26、1338 8+7+6 通过。Gen2/3 编译器与 Boot 的 ELF 及 ABC 各自逐字一致，两棵树一致。Boot SHA-256 `f5dbc824b0545172c3a6496c78a240b14e2e70329515142c2f1949ba3143302b`。固定组 `$P/final09-run.log` 直接复用同树制备，build/list 与清理未分项的按完整墙钟计。语法、Gen1、桥 13/84/13，123 项中通过 110，条件排除 13，无新增失败。驱动 19.456 s、整命令 19.969 s。AC-01/02 转独审，T-07 未始。

**2026-12-31 · T-06 · stage: review · r5 · pass。** [第三轮独审](../reviews/plan-1533.md#round3) `62c6fb6757` 核 `0e106df356` 相对 `7dbd22d6c6` 的 AC-01～03、SD-01 与 D-1528-01。55+5 复验 5.916 s、44 变体 7.040 s，另 38 例中 21 对合法、14 对拒绝、3 已知差异不计通过。原两轮阻断已闭合。1535 仍有共享层修复，须在新联合候选重验并更新独审结论，未准合入。

**r6 · 同版复核。** 仅重开 T-05/06，r5 在 `0e106df356` 已通过的实施与独审记录保留。因 1535 共享层需要履行第三轮修复，重新验证同一个新候选，未经独立复核不得合入。

### r6 与 1535 第三次修复的同版复验

- **T-05 进行中。** `19380ac9c3147bed3c224a605e25af27a467b5ec`。CLI 4/4，AAV `960613f0b7`，CLI `8e6820ca49`，依赖检查 3.637 s。追踪器编译、制备和执行 3.025/41.234/27.387 s。pair10 debug 与 release 39.162/69.578 s。调试与 Gen2 清单 `997361c678…`、`645332b784…`。两版分别跑 replay 55 项和 5 个反控 6.616/6.350 s、变体 44 项 7.724/7.486 s，均通过。默认 RACE 0.081 s。Gen2 编译器 `b56016579575a4c99084983fafe832995470deea060e9c930477745acf840a2d`。M7 闭包 124.815 s，Spark 5/5（内测 7.79 s，整命令 12.437 s）。固定组制备 14.181 s。三代和固定组执行另记。

**2026-12-31 · stage: work · T-05 冻结。** r6，`plan-1533-dev@19380ac9c3147bed3c224a605e25af27a467b5ec`，专树和依赖同上轮。三代制备整命令 2630.106 s，Gen3 编译器和 Boot 1378.06/1422.87 s，`$P/v12/m7-c1/m7-c1-receipt.json` SHA-256 `bfb8c1a8e32a8baa7d3dc31d9e3b3fad9ae196807d5fc0c2f6f2c88ac69a80da`。三代逐行对齐 821 行 14 字段，每代实跑 752、复用 0，646 通过、102 具名缺口、1084 原有 4 失败，另 69 未配对。对照 1509 仅 1346、1086、1145 两项合计四条诊断从 mir 提前到 verify。12 探针、AMP 57+26、1338 8+7+6 均通过。编译器、Boot 的 ELF 及各自 ABC 均 Gen2/3 逐字相同，跨树一致，Boot SHA-256 `f6651d944cc7e9a11c64407ddaefb247479b1471d1e43ef305b39573218720e5`。固定组复用本树制备，`$P/final10-run.log` 未拆分 build/list 与清理，语法、Gen1、桥 13/84/13，123 项中 110 通过、13 条件排除。驱动 19.523 s、整命令 20.035 s。既有告警同上轮，范围 diff 空白检查通过。AC-01～02 转第四轮独审。合入复验待 T-06 通过。

**2026-12-31 · r6 T-06 · stage: review · needs_fix。** [第四轮独审](../reviews/plan-1533.md#round4) 单独提交在 `plan-1533-dev@e584a95a8b3110dc4a7a8d1ec9ccf70daf51b9a8`，核 `19380ac9c3147bed3c224a605e25af27a467b5ec`，基面 `7dbd22d6c6`。合入前可用 `git show e584a95a8b:docs/reviews/plan-1533.md` 查全文。AC-01～03 未通过。原 55 项、5 反控、44 变体通过，F-01/02 维持此前结论。F-03 的泛型多参写回丢失，具体版两端 42，泛型版 AAV 21、原生拒绝。F-04 的实例内同根访问冲突被错误放行。把展开源码逐字作为新工程输入则写回和拒绝均恢复。既有覆盖检查了重解析的形参模式，没有在实例调用路径同时核对整组写回及隐式接收者。原 r5 通过仅绑定旧候选。[D-1533-02](KNOWN-DEBT-AND-RISKS.md#L8716) 阻断交付，D-1528-01 暂不关闭。

### r7 · 退回联合修复

保留 T-01 和各轮实测。重开 T-02～05，T-06 须按同版重新独立复审。下一轮须对照普通源码、仅增加模板、真实实例及展开后原文，覆盖接收者、借入返回、异根与写回顺序。验收阈值不变。当前未合入、未发布规范、未交下游。用户已再授权最多三轮修复，本轮为追加授权第 1 轮。

**2026-12-31 · stage: work · T-02～05 冻结（v13）。** `plan-1533-dev@9fbfecc857fa4276bc5da6048875988b411f33ed`（基面 `c20a1270b6`，与 `plan-1535-dev` 逐提交一致），专树 `/home/zpm/autostack/.wt/lang-1533/auto-lang`，只读依赖 `auto-parser@58dfaa8437`、`auto-down@ec81459e1b`。共享修复 `da39e5f74d` 修复模板展开后写回（`semantic_driver.at` 在 `expand_instances` 后强制运行 `run_resource_stage(post_expand=true)` 并跳过未展开模板函数的预改写）、括号/字段链接收者冲突及活动视图返回跟踪；1533 专测 `9fbfecc857` 新增 `replay.py --combined`（25 项，覆盖 F-03 泛型多参写回 42 与 F-04 实例内同根/括号/字段链拒绝）。
- 编译器指纹 `476ffb174d046a4d447920864953311e4ddb4a0dd0b484c9fa4cbaab349fb1ba`（`trace12/trace/probe` 与 `pair11/debug` 一致）。CLI 单测 4/4、依赖隔离检查通过、默认 RACE（`ace_impl=rust`, `sdk_probed=false`, `1/0`）通过。
- Debug SDK（`pair11/sdk`, digest `155eb349480f…`）与 Gen2 SDK（`gen2-11/sdk`, digest `3672f8f3ba8a…`）三组全通过：`replay`（55 项）7.90s / 9.04s、`--variants`（44 项）8.66s / 8.62s、`--combined`（25 项）3.05s / 3.02s（均 ≤ 10s）。
- M7 闭包 6/6（139.57s）；Spark 集成 `spark_gen1` 5/5（8.59s）。三代自举 `$P/v13/m7-c1`（大核 `5-9,15-19`，803.53s，前两次 7 核/含小核重放触发 3/5 例 `json-csv` 15s 超时，不计通过）：收据 SHA-256 `dee0b5230e3a863a068b7ab8564f897040ccfd81b3f2fb2eca66bf8fab74e55a`，三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），Gen2=Gen3 编译器 SHA-256 `887778c21ebf016d30f979110691088601c5c14cffafb40147ed5aa001547ae9`、Boot SHA-256 `06d0ab2bd71633e57473837821173c2644b3cb43e6abe5cfd9c07eec19f93c43`（与 1535 跨树字节一致）。
- 固定组 `$P/final11-run`：**110/110 通过**（`ace-aac-syntax` 13 / 2.94s、`ace-aac-gen1` 84 / 17.44s、条件排除 13、`ace-aac-bridge` 13 / 1.28s，驱动 21.70s）。AC-01～03 转第五轮独立复审。

**2026-12-31 · stage: review · 第五轮独审 `needs_fix`。** [第五轮独审](../reviews/plan-1533.md#round5) 核 `9fbfecc857`：原 F-01～F-04（含泛型多参写回、变体载荷与实例内同根冲突）均已闭合，3 组套件（124/124）通过；对抗探针新发现共享层 `da39e5f74d` 两项阻断（F-05a：`enclosing_loop_of` 漏 `"aac-for-cond-stmt"` 致 `for (cond)` 悬垂视图原生 `SIGSEGV`；F-05b：同块死 `str` 视图前后端生存期不一致，AAV 42 而原生拒 `mir.mut-conflict`）。进入追加授权第 2 轮修复。

**2026-12-31 · stage: work · T-02～05 冻结（v14）。** `plan-1533-dev@6953a64168ed02a3ab4cfbe90d317e2b5d871b5f`（已变基至 `master@bf110fcb6d`，与 `plan-1535-dev` 逐提交一致）。共享修复 `ccb4a5cc57` 在 `resources.at` 统一 `check_live_local_views` 为词法块级生存期（对齐 `lower_base.at`）、补齐 `"aac-for-cond-stmt"` 与外层循环扫描、并在 `bound_group`/`check_statement_conflicts` 拦截显式/隐式移动及直接写入；同时在 `m8-aace-cli.rs` 补齐 `build --verify-run` 信号终止判败。1533 专测 `6582d79faf` 将 `replay.py --combined` 扩展至 31 项（新增 F-05a/b 回归与正控）。
- 编译器指纹 `ba47ef6aaa934205bfac28699359e3f0db0a42520e8437726926cd7055bfb09a`（`trace13` 与 `pair12/debug` 一致）；CLI 单测 4/4、依赖隔离与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair12/sdk`, `7434c8a21b2d…`）与 Gen2 SDK（`gen2-12/sdk`, `b7ad25435676…`）三组全通过：`replay`（55 项）7.19s / 6.72s、`--variants`（44 项）8.24s / 7.79s、`--combined`（31 项）3.70s / 3.01s（均 ≤ 10s）。
- M7 闭包 6/6（153.69s）；Spark 集成 `spark_gen1` 5/5（9.88s）。三代自举 `$P/v14/m7-c1`（大核 `15-19`，3090.79s，收据 SHA-256 `e18c0873d41ae18841e68d0c56e0a4f089dec291c22d0bd6ff557b578a6e7949`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），Gen2=Gen3 编译器 SHA-256 `f5556a9bcb6380b7a210eb111a007c883c696168afd8145563259db6c63d7189`、Boot SHA-256 `2ecc4b2ca5a5944a31b8bffa36a4fc947f3db4585902e6ca95cf8ce5c02ff77b`（与 1535 跨树字节一致）。
- 固定组 `$P/final12-run`：**110/110 通过**（`ace-aac-syntax` 13 / 2.77s、`ace-aac-gen1` 84 / 17.39s、条件排除 13、`ace-aac-bridge` 13 / 1.26s，驱动 21.46s）。AC-01～03 转第六轮独立复审。

**2026-12-31 · stage: review · 第六轮独审 `needs_fix`。** [第六轮独审](../reviews/plan-1533.md#round6) 核 `6953a64168`：原 F-05a/b 及 CLI 信号判败已闭合，3 组套件（130/130）与固定组（110/110）全通过；对抗探针在 `ccb4a5cc57` 发现三项遗漏（F-06a：`is_direct_return_expr` 误豁免 `return x.move`；F-06b：花括号构造器 `ctor-expr` 落在不可达的 `call` 分支；F-06c：列表字面量 `array-lit` 未扫）。进入追加授权第 3 轮修复。

**2026-12-31 · stage: work · T-02～05 冻结（v15）。** `plan-1533-dev@ef5196a7fe4d5fb64e0849699a650b2fd25b0b52`（已变基至 `master@30d29bbbbf`，与 `plan-1535-dev` 逐提交一致）。共享修复 `63f3ae19bb` 将 `types` 表传入 `checked_accesses`，引入通用的 `type_moves_on_value`（对齐 `lower_base.at:transfer_op` 与 `av-core/src/ownership.rs` 覆盖 `Str`/含资源记录/枚举/`Option`/`Result`/`List`/闭包），移除 `is_direct_return_expr` 豁免，补齐 `ctor-expr`、具名位置构造器 `named-arg`、`array-lit`/`auto-array-lit`、集合修改接收者及 `bound_group` 同调用 `moved_reqs` 检查；1533 专测 `ff0b9ce357` 将 `replay.py --combined` 扩展至 36 项（新增 F-06a/b/c 回归与正控）。
- 编译器指纹 `77f075d0623845ecd0ecb7a5c1523f3c96debf2bed6ad5005f9e463bd2099484`（`trace14` 与 `pair13/debug` 一致）；CLI 单测 4/4、依赖隔离与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair13/sdk`, `37e8ba07e332…`）与 Gen2 SDK（`gen2-13/sdk`, `7a59bd9fb142…`）三组全通过：`replay`（55 项）6.23s / 5.85s、`--variants`（44 项）7.26s / 7.11s、`--combined`（36 项）3.29s / 2.82s（均 ≤ 10s）。
- M7 闭包 6/6（155.23s）；Spark 集成 `spark_gen1` 5/5（9.71s）。三代自举 `$P/v15/m7-c1`（大核 `15-19`，2639.94s，收据 SHA-256 `27bf0a994ee043e1c9b2ec8ec080f06e4b1c83fd80d114bc269d3a9d2f729111`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），Gen2=Gen3 编译器 SHA-256 `08ce4b044cb55d21df1e1241f90528e3d80b2a16dece7e3bc0f16bcbc268ea48`、Boot SHA-256 `f77c9e918286335d7a5c2b4f8f382323a45a3961711ae0ed265ae3d3ed01a63b`（与 1535 跨树字节一致）。
- 固定组 `$P/final13-run`：**114/114 通过**（`ace-aac-syntax` 13 / 2.65s、`ace-aac-gen1` 88 / 15.67s、条件排除 13、`ace-aac-bridge` 13 / 1.11s，驱动 19.47s）。AC-01～03 转第七轮独立复审。

**2026-12-31 · stage: review · 第七轮独审 `pass`。** [第七轮独审](../reviews/plan-1533.md#round7) 文档提交 `plan-1533-dev@e430d18ae21258c0a9e5078d1de440bd8d4e7e5b` 核 `ef5196a7fe4d5fb64e0849699a650b2fd25b0b52`（基面 `30d29bbbbf`）：AC-01～03 与 SD-01 全部签核，三组专测（55+44+36，均与 `g2-13-*` 字节一致且 ≤ 7.26s）、固定组 114/114、三代 Gen2=Gen3 零字节差及双 SDK 全量对抗探针均通过，无阻断发现。因与 1535 共用联合候选提交栈，等待 1535 修复 F-10a/b/c 并同版复核后联合合入。

**2026-12-31 · stage: work · T-02～05 同版复核冻结（v17，含 v16 首败）。** `plan-1533-dev@c00dd9e0638985e67c8a422e9ba133b7cc319327`（已变基至 `master@24738e7fe6`，与 `plan-1535-dev` 逐提交一致）。承接 1535 共享修复 `e2f18be1b5`（F-10a/b/c）与步数预算优化 `c00dd9e063`（修复 v16 `0b55762c0a` Gen1 在 `001_nested_mutfn` 的 `trap:Budget` 首败）；1533 专测 `726f0aa737` 将 `replay.py --combined` 扩展至 38 项（新增 2 项泛型双隐式 `Str` 移动与隐式移后调用回归）。
- 编译器指纹 `896415715e0639a1a2205dba8a837512af760a9be43aa0fc00cdc6edf6b0c2f8`（`trace16` 与 `pair15/debug` 一致）；CLI 单测 4/4、依赖隔离与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair15/sdk`, `a094b85b5f85…`）与 Gen2 SDK（`gen2-15/sdk`, `79eff251d63b…`）三组全通过：`replay`（55 项）5.93s / 5.66s、`--variants`（44 项）6.89s / 6.91s、`--combined`（38 项）3.10s / 2.77s（均 ≤ 10s）。
- M7 闭包 6/6；Spark 集成 `spark_gen1` 5/5（8.52s）。三代自举 `$P/v17/m7-c1`（大核 `15-19`，2617.87s，收据 SHA-256 `70a1751dcc6d05833faed40a20d75bd0bf00b07bf3af88d896596ce37dc38895`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），Gen2=Gen3 编译器 SHA-256 `7841032aed37d1f78f4ebfcd620ba133ae08e4d0a498248646f0135bd4c96336`、Boot SHA-256 `3a8992fe24902a86400cd8772ab2dd6a5cf343590a62a20c0c86073b5b4a3262`（与 1535 跨树字节一致）。
- 固定组 `$P/final15-run`：**114/114 通过**（`ace-aac-syntax` 13 / 2.66s、`ace-aac-gen1` 88 / 16.04s、条件排除 13、`ace-aac-bridge` 13 / 1.17s，驱动 19.91s）。AC-01～03 转第八轮独立复审。

**2026-12-31 · stage: review · 第八轮独审 `needs_fix`。** [第八轮独审](../reviews/plan-1533.md#round8) 文档提交 `plan-1533-dev@1b7ae108a9`（原 `c7d4f69c9a`）核 `c00dd9e063`：原三组套件（137/137）、固定组 114/114 与三代自举全通过；对抗探针发现与 1535 同源的两项阻断（**F-07a**：`take(a.mut)` 解析为 `take-atom` 跳过 `mut` 写回；**F-07b**：未被 `desugar_mut_params` 改写的含循环/返回 `T` 的泛型 `mut` 参数静默丢写回）。进入再追加授权第 2 轮修复。

**2026-12-31 · stage: work · T-02～05 同版复核冻结（v18）。** `plan-1533-dev@71c74a97e6b914781b978dc0e87834c526e9dd3e`（已变基至 `master@de0c8ac339`，与 `plan-1535-dev` 逐提交一致）。承接共享修复 `177359b4ec` + `71c74a97e6`（闭合 F-07a `take-atom` `mut` 写回、F-07b 改写后拒绝写入 `parameter_slot()`，以及 1535 F-11a/b 变体/闭包所有权与捕获修复）；1533 专测 `beb9ccdefd` 将 `replay.py --combined` 扩展至 44 项（新增 F-07a 泛型 `take(x.mut)` void/non-void、F-07b 泛型循环/返回 `T` 拒绝及 F-11a 泛型枚举隐式移动与重赋正控）。
- 编译器指纹 `654e3aba98e3ca21dfd08ab6dea4c3811fa81f73eb4ae45bf21b786fd184cc0a`（`trace17` 与 `pair16/debug` 一致）；CLI 单测 4/4、依赖隔离（0 违例）与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair16/sdk`, `0874a5dc3881…`）与 Gen2 SDK（`gen2-16/sdk`, `92c188f9af3e…`）三组全通过：`replay`（55 项）6.28s / 5.79s、`--variants`（44 项）7.18s / 7.12s、`--combined`（44 项）3.73s / 3.22s（均 ≤ 10s）。
- M7 闭包 6/6；Spark 集成 `spark_gen1` 5/5（3.71s）。三代自举 `$P/v18b/m7-c1`（大核 `15-19`，2639.15s，收据 SHA-256 `f6346aa7eaca89e16e9bd19329ed13a8c676a7c062fe96ac94b5c435ba141d86`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），Gen2=Gen3 编译器 SHA-256 `3ae983a7f1c321509a1b30f3c9da9c070309748515777ec4f1e07cead589ada8`、Boot SHA-256 `1d37c4db509d25afde6923a65659c2bcae13f9fa95e35e9274385f217ac2fd97`（与 1535 跨树字节一致）。
- 固定组 `$P/final16-run`：**114/114 通过**（`ace-aac-syntax` 13 / 2.57s、`ace-aac-gen1` 88 / 15.76s、条件排除 13、`ace-aac-bridge` 13 / 1.13s，驱动 19.50s）。AC-01～03 转第九轮独立复审。

**2026-12-31 · stage: review · 第九轮独审 `pass`。** [第九轮独审](../reviews/plan-1533.md#round9) 文档提交 `plan-1533-dev@37b756ac14`（原 `5b6d02185f`）核 `71c74a97e6`：AC-01～03 与 SD-01 全部签核，三组套件（55+44+44=143 项逐字节一致且 ≤ 7.48s）、固定组 114/114、三代自举与 105 项双 SDK 对抗探针全通过，零阻断发现；因与 1535 联合交付，随 1535 修复 F-12a/b/c 于 v19 同版复核。

**2026-12-31 · stage: work · T-02～05 同版复核冻结（v19）。** `plan-1533-dev@37b756ac144cdaa8c1cd6d3f8acae8b3336a6047`（已变基至 `master@19f4b125e1`，与 `plan-1535-dev` 逐提交一致）。承接共享修复 `94ab377cdd`（F-12a/b/c 闭包同调用/字段/下标视图冲突与变体载荷二次移出）与 1535 专测 `9701ffbe85`。
- 编译器指纹 `6675e8253e464843df5bdb1be51893bfd99675a1fd7e570630b28f084bf297d3`（`trace18` 与 `pair17/debug` 一致）；CLI 单测 4/4、依赖隔离（0 违例）与默认 RACE（`1/0`, `sdk_probed=false`）全通过。
- Debug SDK（`pair17/sdk`, `41968e6aa5aa…`）与 Gen2 SDK（`gen2-17/sdk`, `ef7e424987b9…`）三组全通过：`replay`（55 项）7.73s / 5.92s、`--variants`（44 项）8.51s / 7.19s、`--combined`（44 项）5.31s / 3.26s（均 ≤ 10s）。
- M7 闭包 6/6（158.00s）；Spark 集成 `spark_gen1` 5/5（3.19s）。三代自举 `$P/v19/m7-c1`（大核 `15-19`，`ld.lld`，2701.06s，收据 SHA-256 `df727229631441d737ea5065561a55f743bb1b9b19c0425f0ac9a2ac447251b6`）：三代 CL 各 821 行（752 实跑，646 PASS / 102 named_gap / 4 既有 1084 FAIL / 69 未配对），Gen2=Gen3 编译器 SHA-256 `e579c2ddc3eb1b67481fe186d25acbb074892e2cb1f2f07b32e78c91b12452b9`、Boot SHA-256 `310cb82ce058ffcccbe4bffb38789871b2da4d658373cc6294bb8faca21dc956`（与 1535 跨树字节一致）。
- 固定组 `$P/final17-run`：**114/114 通过**（`ace-aac-syntax` 13 / 2.68s、`ace-aac-gen1` 88 / 15.90s、条件排除 13、`ace-aac-bridge` 13 / 1.16s，驱动 19.78s）。AC-01～03 转第十轮独立复审。

**2026-12-31 · stage: review · 第十轮独审 `pass`。** [第十轮独审](../../reviews/plan-1533.md#round10)（`plan-1533-dev@dfb26619cf` → 等价 `4a92bb82f2`）核 `37b756ac14`：AC-01～03 与 SD-01 全部通过，143/143 专测逐字节一致且 ≤ 7.14 s，双 SDK 泛型 F-12a/b/c 与 F-07a/b 探针全通过，零阻断。

**2026-12-31 · stage: merge · `landed` / `canonical_verified` / `archived`。** 与 PLAN-1535 联合快进合入 `master@4a92bb82f2636f0528c67d39f6a9368cdefb22f7`（73/73 `range-diff` 全等，`diff --check` 与 `aace-module-dependencies.py --check --check-m8-isolation` 通过）。SD-01 已落地 [aac-instantiation-and-cte.md](../../specs/auto-ac/aac-instantiation-and-cte.md)，交付报告 [plan-1533.md](../../reports/plan-1533.md)，`D-1528-01` 与 `D-1533-02` 已关闭，`D-1533-01` 维持 OPEN；路线图已更新并归档至 `docs/plans/archive/`（`5edc6a09c0`）。

**2026-12-31 · stage: merge · `cleaned`。** 守卫检查通过（零未提交改动、零符号链接、73/73 提交全落主）。移除专树 `/home/zpm/autostack/.wt/lang-1533/{auto-lang,auto-parser,auto-down}`（3.189/0.011/0.022 s）及空组目录，删除 `plan-1533-dev`（原 `dfb26619cf`）；清理 `/home/zpm/autostack/plan-artifacts/plan-1533` 共 119,007 文件 / 28,731,754,040 B / 0 符号链接（3.062 s，完成于 `2026-12-31T19:09:43+08:00`），并更新 `plan-artifacts/.retention/policy.json` 为 `deleted`。本案编号非整十，不单独触发周期全量批量回归。

## 10. 待澄清事项

T-01 由本案与 1535 负责人用具体声明、既有所有权合同和实际调用指令核定裸实参传 `move` 形参的消费及再用规则。原生返回 42 或 AAV 中止均不能证明合法。若现有语义不能裁决，列出最小差异交语言负责人裁定，再实施依赖该决定的路径。
