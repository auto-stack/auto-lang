---
plan_id: PLAN-1525
status: archived
feature_name: ace-three-gen-preparation-recovery
author: [Codex]
created_at: 2026-12-28
updated_at: 2026-12-28
plan_revision: 1
priority: P0
depends_on: [PLAN-1504, PLAN-1508, PLAN-1509]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-certification]
current_step: 6
total_steps: 6
---

# [PLAN-1525] 恢复 M8 主线的三代制备与固定组验证

## 0. 变更摘要

1483 合流核验发现已交付的三代测试前置与 M8 生产者不兼容。另案恢复固定组在干净 Spark 专树独立运行的能力。修复合回后由 1483 在原树重制并复审受影响部分。用户已确认 r1。

## 1. 目标

在不改变生成器准入、语料分母、父门、产品行为和认证标准的前提下，使显式制备可从空目录开始，四项日常测试能凭同版证据区分真实候选、过期件和错误件。

## 2. 架构方案

保持 prepare_m7_c1_three_gen 显式生成证据、gen-next 独占创建子目录、m7_c1_three_gen_certification 只读消费、aac-cert 独立裁决。只在制备器和测试中匹配实际生产协议并增加反例。消费时不得隐式构建。

## 3. 技术栈

DGX Spark Linux ARM64，Cargo 锁版，release 自举工具、runtime-release、直接 AAC 生成器，dev/test 日常验证。新建 lang-1525 独立组，auto-down 兄弟树与只读 auto-parser@58dfaa8437e86ce0dab69cc2ab81883684975d03。所有临时物仅放其已登记的 plan-artifacts/plan-1525。

## 4. 需求分析与背景调查

[总览](../../specs/overview.md) · [认证 §7～9](../../specs/auto-ac/aac-certification.md) · [Design 78 §4～5](../../design/78-v06-aace-and-product-architecture.md) · [M8 路线](../../design/strategy/v06-m8-delivery-roadmap.md) · [M7 签收](../../guides/m7-bootstrap-signoff-checklist.md) · [M8 签收](../../guides/m8-candidate-signoff-checklist.md) · [1508](../../reports/plan-1508.md) · [1509](../../reports/plan-1509.md)

- master@997217a845 与 1483@5432d9b49c 的下述三个文件无差异。scripts/test-groups.toml 的 ace-aac-gen1 包含四项三代日常测试，必须先有真实 m7-c1-receipt.json。1508 的分步生成器验证和 1509 的单代 CL 不能替代本案三代复验。
- tests/aac-gen1/examples/prepare_m7_c1_three_gen.rs:801 预建 generator/genN 目录。src/bin/gen-next.rs:1014、1313 委托独占 create_dir。用同版 release Gen1 和锁版解析器在隔离空子目录复现 --build-generator，0.130 s 返回 1、gen-next.output、os error 17，目录为空。制备器重用分支读取 binary_sha256，实际 m8.a2.generator-direct-aac-build/1 写 elf_sha256。仅删 mkdir 仍不能安全重入。
- tests/aac-gen1/tests/m7_c1_three_gen_certification.rs:470、646 仍写死 M7 的通过、失败、具名缺口为 635、31、86。1509 的 M8 单代实测为 646、4、102。先独立验每行的归属、实际路径与三代等价，拒绝用运行时结果为自身设预期。

## 5. 详细设计

1. 全新输出仅预建父目录。有效重入按实际 schema、构建路径、目标、锁版源码、当代父编译器、Bridge、ELF 大小与实际摘要、静态审计及无回落标志校验。不可只信 JSON。残缺、过期、非空冲突、跨代错件均明确拒绝。保留现场，调用者可指定新根重制。禁止覆盖未知目录，禁止给收据补写别名。
2. 在相同工具和完整预算下，独立运行 Gen1/Gen2/Gen3，冻结 47 文件 821 行、752 required 与 69 无配对。对照 1509 逐行核新过 11 条及历史失败转具名缺口的明细，三代均应为 646 通过、4 失败、102 具名缺口、0 适配错误，包含原 67 Python 缺口。缺任一证据或分布变化须调查，禁止放宽成范围或按产物自适应。实际不符回报具名阻断。保留 144 编译期负控、AMP、1338 与三代 ELF/ABC 固定点。
3. 仅在上述前提通过后同步 V03、V04 的版本化测试预期和负控。真实 646/752 仍须 exit 3、cert.cl-incomplete 并核精确分子分母。保持既有未闭项、检查、原始签收历史与默认 RACE 不变。不修改产品 Worker、链接、运行时、自举路径、预算或任何 1483 候选。

### 规范增量

无。历史 M7 结果仍有效。仅修复调用者与现行 M8 合同的衔接，不改交付规范。报告列出实测与历史的差异，更新在途阻断记录。

## 6. 测试设计

以下均待在本案新树执行，记录分段时长、首败、条件排除与恢复。按 1504、1508 及 1509 入口制备，不继承外部候选、切片、实验或恢复变量。

~~~bash
set -eu
export AUTO_PARSER_DIR="$(realpath ../auto-parser)" AUTO_PLAN_ARTIFACTS="$P" M7_C1_DIR="$P/m7-c1" TMPDIR="$P/tmp"
mkdir -p "$TMPDIR"
cargo run --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen -- --out "$M7_C1_DIR"
cargo test --offline --locked -p ace-aac-gen1-conformance --test m7_c1_three_gen_certification -- --test-threads=1
python3 -B scripts/fixed-tests.py ace-aac-gen1 --prepare-only --debug-tools --out "$P/prepared"
cargo t ace-aac-gen1 --run-prepared "$P/prepared/prepared.json" --out "$P/validated"
~~~

- V-01 先复现独占冲突。新根运行后同根重入并核三份实件。副本反转锁版、父编译器、编译路径、摘要、篡改一字节、未知非空子目录与丢件，逐例核拒绝与原始文件完整。新增快速测试每例含清理 ≤10 s，长制备独立计时。
- V-02 重跑三代全语料、前端五模块与语法变异、搬移执行、AMP 与 1338。保留三代逐行对账、所有父门负控。总量不变但调换两行状态仍须识别。三代未完整重放时不出通过结论。

## 7. 验收标准

- AC-01 · work　V-01 冷制备、有效重入和全部无效输入符合，错误输入 0 写穿、0 误复用。
- AC-02 · work　V-02 三代编译器与 Boot 按既有固定点要求逐字节核验，五模块 0 差异，每代 821 行完整、752 必需、0 复用、0 适配错误，冻结分布及逐行判定一致。AMP 57+26、1338 共 21 项保持。真实不完整候选父门拒绝。
- AC-03 · review　独立重查原始证据、计数来源、代码、反转与未验项，重放正负控，确认未改认证边界及无遗漏。
- AC-04 · merge　冻结并集及四项三代测试通过，复核子收据与原排除，归档、守卫清理，交回 1483 重制。不得用 1525 材料替其他计划充验。

## 8. 执行步骤

- [✅] T-01 work · 获确认后从 master 建独立组，冻结身份、语料及负控，复现并登记首错。
- [✅] T-02 work · 接 T-01，修复制备器独占调用与重入，执行 V-01，核 AC-01。
- [✅] T-03 work · 接 T-02，三代实跑并核 M8 逐项期望，保留所有拒绝，执行 V-02。
- [✅] T-04 work · 接 T-03，跑目标组核 AC-02，记录所用制备路径、摘要与量化结果。
- [✅] T-05 review · 独立审查 AC-01～03，记录规范影响，未通过则原树修复后再审。
- [✅] T-06 merge · 接 T-05 通过，冻结组核 AC-04，合回 master、报告、归档、清理和批次检查。

## 9. 复审记录

stage: new · PLAN-1525 r1 · Spark 取号 a47ab315f0 · outcome: pass（起草） · next: 用户确认 §0～8 后 work。1483 的原审批未覆盖独立三代认证工具修复。

stage: work · 用户已确认 PLAN-1525 r1（e722d97299 §0～8，blob c63c9b781a25730c7d186b296835ffe5df41f824），优先恢复三代认证制备，保留认证标准和资源预算。next: T-01。

stage: work · T-01 开工 · 主检出 f0e54bac1e 建 ~/autostack/.wt/lang-1525/auto-lang（plan-1525-dev），同组 auto-down@ec81459e1b、auto-parser@58dfaa8437 均 detached，三仓 clean、无链接。材料 ~/autostack/plan-artifacts/plan-1525 已登记。Cargo.lock 5cc066a37f65、profiles.locked.json 2ebec8b04e66、language.suite.ad 939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc。保持原 8s/10s 与 25s/30s 及 Gen2/3 1200/3600s。原树 1483 的前置实跑在 1887.307 s 失败，三代固定点通过，gen-next.output 报 os error 17。本树独立冷制备复现，不取用原件。首次启动器误留 1483 分支守卫，rc=1，未构建，已改为 1525。检测到 edit-039 Cargo PID 1343763，等待期间只做静态核对。

T-01 验证口径 · 对照 1501、1509 及 ac_gen1.rs，47 文件原序 821 行，含 69 无配对，752 必需。应为 635+11=646 通过、31−27=4 失败、86+27−11=102 具名缺口，其中 67 Python。144 编译期负控按 parse/resolve/verify 分别 11/110/23，运行出口误接受 0。逐行核状态和路径，单行漂移与等数互换均须拒绝。

stage: work · T-01 完成。候选 f0e54bac1e，首个等待调度器只等未构建，停止自己的等待器后再次核全机空闲。10:08:28～10:15:59 等 edit-039 及 os-148 编译/测试。runtime-release 1.705 s、release 工具 55.861 s、prepare-gen1 --mode release --cold 带 Boot 101.760 s。用同一父件执行 gen-next --target linux-arm64 --build-generator，预建空子目录 rc=1、0.124 s、os error 17 且无写入。改新子路径 rc=0、10.937 s，elf_sha256 2bf101e231e82a30…，无 binary_sha256。独立按原始 suite 顺序提取 case/check/case_file/expect/status，TAB 分列、LF 结行的 821 行 SHA256 70008d5e11f36814c6d0cfba2c7bc5320bc70ebdd3392ecd8547a5493770442c，144 编译负控的 111 通过、33 具名缺口，预期已在真实三代实跑前冻结。next: T-02。

stage: work · T-02 专树 dc9eeaa62d。gen-next 独占创建，按实际 elf_sha256、ABC、静态审计、编译器和 Bridge 实件、10 份锁版源码与独立分代绑定拒绝过期件。cargo test --offline --locked -p ace-aac-gen1-conformance --example prepare_m7_c1_three_gen 显式隔离副本 13/13，编译 40.89 s、运行 5.02 s、整 45.951 s，dev build 29.98/30.024 s。完整冷根、有效重入归 AC-01 合验，未提前签收。

T-03 开始 · 原 1338 Native conformance 7 条在缺 Windows SDK 时全部提前返回，186 过滤，编译/运行/整命令 20.36/0.15/20.568 s，计 0 通过。复用七例原样本、原循环、原断言于显式 Spark ELF 测试。首次 6/7（8.83/16.00/24.894 s），V02 多模块入口需按现有 Linux 命名由 main 对应 d_main。等待 edit-039 PID 1455667 后重放 7/7，69 过滤，6.87/16.79/23.706 s，共 142 次请求、8 源拒绝、133 ELF 返回、1 观察上限拒绝，含完整 496 退出值。1197f09d5d 为制备器增加实跑计数与 CL 全执行见证。

T-03 现场 · 1197f09d5d 初次冷根 102.46 s 完成 release Gen1。静态预审发现已标记根仍可能混入陌生文件。10:28:35 主动停止本案试跑（rc=143，未签收），将本次输出和两缓存隔离至本 scope 的 first-attempt。bf894a7f02 增补清单、工具和运行库摘要、外来文件与链接拒绝、分代 Boot 身份以及独立语料核对。等 edit-039 Cargo 1495723/1505331 后，V-01 原命令加 --include-ignored --test-threads=1 --nocapture，14/14，5.65/5.11/10.802 s；dev build 6.44/6.481 s。10:31:30 按 §6 新空根及两空缓存完整制备，release Gen1 114.82 s，generated-auto-av，cache_hit=false。三代 CL 前已从 1509 交付记录提取 11 条、编译器规则表提取 27 条逐行复核。

T-03 · 10:31:30～11:17:13 专树 bf894a7f02 全程首轮。Gen2 编译器/Boot 286.17/294.71 s，Gen3 1460.87/1515.70 s。cmp Gen2 与 Gen3 的 Compiler/Boot ELF、对应 ABC 全同，大小 13710680/1024632、7128066/388928 字节；清单摘要 fff2ea17… 与 33be76a3… 不同。搬移 Boot 与 12 探针通过。三代 gen-next --build-generator 分别 11.63/60.31/60.27 s，三份 ELF SHA256 2bf101e231e82a304c21d621c8ca4a04ad1b44280a0134ab3669d29bb65a4402。五模块、8 profile 与单字节语法负控通过。冻结 CL 45.12 s，三代重放 254.17/347.87/347.91 s，各 executed=752 reused=0，三代收据和 JSONL 均实际落盘。汇总误按平铺文件名查源，os error 2，整轮 2742.508 s、rc=1。未签发合格收据，不在残根上续制。

11:17:18 独立按冻结 prior.tsv 直接比对，821 行 × 3 逐项通过。另核 47 份文件摘要、14 个行字段跨代零差异、1509 报告所列 11 例真实执行通过、27 例精确诊断转具名，144 负控无运行。三份 JSONL SHA256 前缀分别 40d9ab7308de、8b05eec1c99d、bb5efc99f51c。完成这些核对后才同步 V03、V04。更正为 suite 解析真实 include 后例程测试 15/15，但首次重复整套解析耗时超单例 10 s，改为正式 suite 解码、按原限制逐一读取并核摘要。独立 emit-cs 0.282/0.219/0.199 s，按当前 1508 后 gen1_modules 和 gen1_compile_modules 查全量 76+59 份，三代 135/135。原 M7 146 是旧签收，保持历史。

stage: work · T-03 完成。专树 9b376e838ddc2e2edb2dbf887b490fe2bd783e7e。原件只保留于本 scope 下 failed-aggregation。新校验器按正式 suite 解码、read_bounded 读取全部文件。显式重核首轮三代 0.17 s，15/15 共 5.16 s。等待 os-121 PID 1856071。11:23:08～12:08:06 新空根、空缓存及原预算从头实跑，rc=0，整 2698.234 s。Gen1 release 未命中 97.74 s。Gen2 279.33/290.30、Gen3 1441.14/1495.85 s，两代编译器与 Boot 及两 ABC 逐字节同。三份生成器 11.58/60.04/59.97 s。前端 15 个文件、8 profile 和单字节变异通过。CL 冻结 4.11 s，三代全重放 249.98/351.07/350.38 s。独立重算 0.056 s，三代各 821 行、752 执行、0 复用、0 适配错误、14 字段逐行一致，535 运行通过和 111 编译期拒绝通过；4 FAIL、102 named_gap、69 无配对。JSONL SHA256 前缀 0dc2993614a5、8b9c137f37f2、01dac3e23fc8。CS 135×3，AMP 57+26，1338 8+7+6，实证请求 142。顶层 SHA256 5e8dcb05736861e31051489954dcc6e4ad3b8e010da81b55a033404c150fa1df。

T-04 目标验证 · 以 §6 同根重入 79.632 s，三代生成器均重新校验实件、CL 均核编译器和逐行身份，sha256sum -c 对生成器收据/ELF/ABC/独立绑定及 CL 收据/JSONL 共 18/18 不变。重入顶层 eab59518e3c97a65…，重复计时不作冷制备。四项日常测试 4/4，编译 0.15、执行 15.17、整 15.355 s。另以 --exact 单跑 V01～04 各 1.49/3.31/1.59/8.76 s，整命令 1.671/3.481/1.747/8.918 s，均含清理。四探针候选正控通过，真实 646/752 明确 rc=3 cert.cl-incomplete，等总数交换及全部父门负控按预期拒绝。

stage: work · T-04 完成，execution_done，候选 9b376e838ddc2e2edb2dbf887b490fe2bd783e7e，基面 f0e54bac1e。AC-01、02 已验证。Cargo --offline --locked 原分组定向验证及新增反例见上。补跑 ace-source-cte 57（51.610 s），ace-av conformance 8（16.564 s，2080 过滤），auto-lang-ace-host m6_inprocess_service 6（84.740 s），ace-native --lib spark_1338 -- --ignored --test-threads=1 --nocapture 7（16.460 s，69 过滤，独立 stderr 142 行）。原 PE 入口复验 4.994 s，7 条 infra-blocked 未计通过。原 1338 同一函数体、样本、断言、循环的 Spark 映射 V01～06、V08 共 3/5/2/5/11/2/114 次，逐项 0.192246/0.349515/0.180659/0.392665/1.313388/0.302464/13.261381 s。最后一项为原 performance::plan1338_v08_native_sustained_memory_bounds，保留 114 次原规模与压力属性，仅显式集成，未降格日常。制备例程 15 例按 --list 名称顺序单进程 --exact 含启停 0.456225/0.314625/0.001460/0.011563/0.323240/0.178408/0.451851/0.462063/0.462964/0.458601/0.446018/0.446923/0.446309/0.455488/0.445855 s。逐文件 rustfmt --edition 2021 --config skip_children=true --check、diff --check 通过。public/{release,debug} 同版制备 27.632/58.741 s，release 命中并 cmp 冷根 Boot 及编译器，debug 未命中。待独立复审与冻结 ace-aac-gen1、ace-native 并集及实收据，按 1449 处理平台条件。无产品规范增量。

stage: review · r1 独立复审 review1525，候选 9b376e838d，正式记录 45fbf80eb3，outcome: needs_fix。AC-02 已验。F-01 · AC-01，完整副本移到 review-moved/m7-c1，44.289752 s 后 rc=1，CL 记录仍绑原路径。失败前删除清单和顶层收据，另改写 84 件，原根未改。回 T-02，在任何删除或覆盖之前核三代 CL 及当前语料，覆盖 --fresh 和普通入口，复验有效重入与四例。

stage: work · T-02～04 修复 F-01，候选 cfd48819660180276f0703818789293ea4fa5709。新旧路径共用 CL producer 身份及 evaluate_corpus_ledger 校验，完整清单、实际生成器、47 份源码、三代路径及语料均在删除前验证。显式 tests::reject_relocated_preparation_without_writes 在真实完整副本上同时测两种入口，2.81 s 含复制和清理，编译 2.88 s、整 5.725 s，顶层时间戳与全目录摘要不变。dev build 4.307 s。原根同命令复验 81.514 s，前后 18+18 摘要一致；独立复算 0.057 s 全同。V01～04 各 1.51/3.34/1.59/8.74 s，共 4/4，命令整 1.676/3.495/1.757/8.904 s。复用原生产者及全量冷证据，改动只提前重入校验并提取已有裁决逻辑，原命令、输入与预算不变。diff、格式检查通过。

stage: review · r1 第二轮独立终审 review1525 · outcome: pass，reviewed_commit cfd48819660180276f0703818789293ea4fa5709，纯文档 f96a2f92de，F-01 关闭。等 os-122 139+25 s。独立例程 16/16 共 8.444 s（新增搬移反控 2.813477 s），Gen3 错路径、错源与正控 3/3 用时 0.599 s，原件重算 0.713 s。已有显式制备 CLI 普通与 --fresh 分别 19.091650/19.211938 s，拒绝错根前后 741 项 SHA、mtime、ctime、inode 全同。AC-01～03 通过。交付合同不变，三个规范元数据列表均空。next: merge AC-04。

stage: merge · r1 · prepared / landed / canonical_verified · AC-04。主线 733c0fc15c 仅新增簿记与 M8.5 文档，三树干净、零链接。7 条提交 range-diff 全等，逐文件无差异，cfd4881966 对应 dd3a543ae3，f96a2f92de 对应 ad4690bd75e8457ce66e4f325182a27272b6eff6。12:31:00 master --ff-only 合入，用户 time_shims.rs 工作保留。无规范或里程碑调整。[复审](../../reviews/plan-1525.md) · [报告](../../reports/plan-1525.md)。

- 等 os-122 75 s 后，cargo t --list、cargo t ace-aac-gen1 ace-native --select-only 0.282/0.112 s。scripts/fixed-tests.py 双组 --prepare-only --debug-tools 115.501 s、rc=2。trace-runtime 构建成功（0.16 s），toolchains.json:128 需要 Windows 的 ace_trace_runtime.lib，与 Spark libace_trace_runtime.a 不同，prepare_tools.py:171 判缺件。后置 grep 因日志未列文件名返回 1，经核文件与代码后单独验证。原 Native 全组不记通过，原 Windows/跨平台条件、audit1027_utf_02 不动。
- 以 §6 的 ace-aac-gen1 --prepare-only --debug-tools、cargo t ace-aac-gen1 --run-prepared "$P/prepared/prepared.json" 验证。整 1.678/16.419 s，制备/驱动 1.547/16.030 s，组 16.013 s，发现清理含组内。source_state 双方 5cda3faffdc2d24f…，78 选中均执行通过，13 原排除，child_validation.valid=true，not_run=0。V01～04 依次 2.221311/4.063670/1.666105/9.157056 s。
- 按 1449、1482 的 Spark 等价验证，cargo test --offline --locked -p ace-native --lib --test spark_async_port_1479 --test spark_elf_1391 --test spark_object_1390 --test spark_runtime_1404 -- --test-threads=1 --skip audit1027_utf_02，77 通过、28 忽略、10 过滤（2.036 s）。runtime 单跑 --ignored project_entry collection_ownership collection_error_cleanup 为 3/3，9 过滤（0.661 s）。显式 --lib spark_1338 -- --ignored --test-threads=1 --nocapture 为 7/7，69 过滤，142 真实请求（16.433 s）。双模式以 public/{debug,release} 执行 --features spark-integration --test spark_gen1 --test spec_param_hir，各 5+4 通过（25.613/18.557 s）。无新增未处理告警。最终顶层收据 c1a40e950c84706f…。
- 归档准备。核 P、专树及兄弟树均无链接和进程引用。第一轮与失败汇总分区、临时副本、复审、制备缓存、public、选择与执行目录全部在本 scope，编译目录在本专树，无外置安装、持有或其他待清理路径。待清理回执。

stage: merge · archived / cleaned · outcome: pass。归档 9b7f233320，计划/复审/报告 SHA256 前缀 1a2c828b2dfe、1417d8218f57、857dffe7e260，27 个本地链接有效。Spark 全组 find -P、lstat、工作树身份与进程引用复核后移除 ~/autostack/.wt/lang-1525/{auto-lang,auto-down,auto-parser} 和组目录（65979 文件、31575957464 字节），删除 plan-1525-dev。P=~/autostack/plan-artifacts/plan-1525 再验后移除 3776 件、4326052706 字节，policy.json 从 active 转 deleted，无持有、无遗留。批次 covered_commit c8dcf43a21 后已归档 1517～1519、1523～1525，无整十交付或里程碑完成。D-1483-01 关闭，后续 1483 另行同源重制。

## 10. 待澄清事项

用户已确认优先执行。无权豁免固定组、改写历史签收或改变产品认证门。
