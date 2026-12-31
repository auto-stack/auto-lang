---
plan_id: PLAN-1540
status: archived
plan_revision: 2
feature_name: aac-mir-text-ordinal-index
author: [Codex]
created_at: 2026-12-30
updated_at: 2026-12-31
priority: P0
depends_on: [PLAN-1490]
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac/aac-mir-lowering, auto-ac/aac-service-boundary]
current_step: 6
total_steps: 6
---

# [PLAN-1540] Auto 中端 · 为 MIR 文本常量建立请求内行号索引

## 0. 变更摘要

r2 已获确认，Spark 执行中。2026-12-30 用户要求先中端再考虑后端；2026-12-31 1520 r3 已合入归档，用户授权本会话连续完成 1540 与 1521，并在 20 核 / 121 GiB Spark 沿用显式绑核（`--pinned-cores`、`taskset -c 15-18`）模式执行 T-04 正式计量。本案只试验 AAC 自身将 MIR 编成 ABC 时的文本常量查找。保持程序 MIR 和 ABC 逐字节一致，不申领用户程序执行提速。无净收益时移除候选并记录完整否决。

## 1. 目标

用 Auto 消除同一请求内反复从头扫描变长文本表的成本。用真实编译器与工程证明热路径、结果和资源边界，核清索引建立、额外内存与退回旧路的代价。一次只改一个因素。

## 2. 架构方案

在既有常量输出遍历中记录非负源行和原始序号，仅在已验证顺序的表上二分查找。原线性实现作为关闭路径、异常形状的兼容路径和测试对照。保留原验证器、原始文本、指令和顺序、诊断位置、所有权及所有执行消费者。实验选择限定在本案制备的编译器源码，禁止新增公开参数、环境后门或缓存捷径。

## 3. 技术栈

Spark Linux ARM64、Auto AAC、ABC、Rust AV 与既有 Bridge 消费者、Python 3 离线核验。仅 auto-lang 写入，auto-parser、auto-down 为只读同组输入。dev/test 与 runtime-dev 走日常验证，正式计量与原认证制备分列。debug/release 仍为公开两模式，RACE 默认，AACE 显式。

## 4. 需求分析与背景调查

- 依据[总览](../../specs/overview.md)、[AAC MIR](../../specs/auto-ac/aac-mir-lowering.md)、[服务边界](../../specs/auto-ac/aac-service-boundary.md)、[Design 85 §2](../../design/85-aace-native-optimization.md#mir)、[中端设计](../../design/strategy/ace-middle-end-optimization.md#ordinal)与[性能路线 §2–4](../../design/strategy/v06-ace-performance-roadmap.md#order)。编制基面 `master@76b86edd7f` 含 [M8.5-E](1532-m85-final-closure-and-dual-track-signoff.md)。1520 旧样本仅作定位。
- [1490](../../reports/plan-1490.md)与[1520 r2 T-03](1520-aace-native-baseline.md)均确认同块同视图重复求长为零，1491 不启动。本案优化编译算法，与改写被编译程序的规则分别验收。1520 尚未合入，已交 T-02/03 的证据足以独立立项。新树重建当前基线，不依赖旧专树或暂存件，不挪用旧计时。正式 D/B 及跨案结论须接已验的 1520 方法与重建结果，缺项保持待验。
- [core_hir](../../../../aac/hir/core_hir.at) 逆序走 AST，decode_text_literal 追加源行、长度和内容，ensure_bool_texts 另有 −10、−11。普通 emit_base_mir 先 [verify_base_with_blame](../../../../aac/mir/verify_base.at)，再 [encode_base_abc_with_foreign](../../../../aac/mir/base_abc.at)。control 12 直接编码。write_function 只发射可达块，write_instr 的文本 Const 取 text_ordinal 首个匹配，线序号为标量数加该序号。缺项返回 invalid_mir_reference。验证器独立扫描，不能用它的开销充编码器收益。
- 2026-12-30 只读解码 1520 独立制备 Compiler-2 的 7,128,066 B ABC（SHA-256 `1c73d6d13d0823398fd81e334019ee6fe0492cd4ed97f633db27962f362f830a`）。与 census `c897cb1ef32fdda1a20b4385ef341c84c3fd5163ae8be199cbfcfdcb8c87b219` 逐函数核名称、槽、块、指令数及位置表序号。3,825 函数、190,264 指令、62,632 Const、7,415 标量与 13,723 文本常量。11,835 条文本 Const 的线序号减标量前缀再加一，求和 **79,971,456**。同算法复算生成器 ABC 776,043 B、417 函数、1,728 文本、1,675 次引用，合计 **1,492,395**。均为旧版成功路径推算的行比较数，未测节时。不得用三次 900 s 超时或独立 3600 s 制备冒充正式性能样本。
- 本案与 M9 的 1533/1535 候选 `4575a6bcc9` 无 base_abc.at 写入重叠。对方变更降级和验证。开工及合流前复核主线、实际输入和消费者，相关变化须重建。不得接管 M9、改生成前端、在 master 写产品或收起本地 WIP。

## 5. 详细设计

1. **基线先行。** 核源码、模块清单、工具链、父编译器、运行库、前端、目标、能力、预算、缓存初态和分支。用[可移植制备入口](../../../../scripts/m8_c1_three_path_recovery.py)的 materialize_auto_parser_auto_project 取组内生成器十模块和入口。先以未改动 AAC 核实文本数、命中、实际行序与扫描分布。用受检 ABC 解码按 Const 类型独立计算比较数，配对小样本逐次核对。先冻结小表策略、预算、输入和统计，禁止看完候选后换样本。
2. **唯一候选。** 在 base_abc.at 的原始总量准入（types + constants + count ≤ 65536）后，沿用每行 account 和 write_text_const，在同一轮登记非负行号与含负行在内的原始序号。短表停用，长表以实际非增顺序为准，乱序整表走原路。只用有界、请求私有容器，长度各不超过已准入文本条数，不按最大源行分配。按非增顺序取最左同键，首重复优先。负行、未命中、不可证明安全时保持旧查找及原首错。不得对文本内容去重或重排。先验证 Auto 的 List 参数传递与容量，避免每条指令深拷贝索引。
3. **保持检查。** 不改 verify_base、account 调用次序和扣费、take_step、截止、取消、8 MiB、清理、故障注入、闭包/外部声明和校验和。索引构建、查询和释放纳入实测。失败不得部分发布或跳过验证。资源边界改变即停用候选。实验开关可由测试专用制备器在独立输入中绑定单一 Auto 常量，原路和候选来自同一冻结提交，显式核唯一差异与各自指纹。不得改签旧件。保留真正未改版 A/A 成本对照。
4. **范围。** 拟增加 tests/aac-gen1 的针对性用例和 scripts/aac_mir_text_index.py 离线驱动及小测。仅复用既有制备、准入、计量和 [AV 解码](../../../../crates/av-core/src/abc.rs)及[验证](../../../../crates/av-core/src/abc_verify.rs)。不改 Rust 降级、机器后端、运行库、ABC 格式、共享缓存和普通认证。验证器查表、源码位置表复制、帧及语言级改写各自保留为线索。
5. **结论。** 达标才推荐保留。无收益时移除候选，重放原路并记录否决。无独占窗口、证据缺失、同源失败不得写成否决或通过。合并时更新专项 §2/4、中端设计和本案报告，公开区分编译器运行与用户程序运行。

### r2 · T-04 绑核计量窗口

1520 r3 已归档至 [archive/1520-aace-native-baseline.md](1520-aace-native-baseline.md)（`master@2e2f6e0afd`）。按 2026-12-31 用户裁定，本案专树变基至含 1520 共用计量工具的最新主线（`aac/`、`stdlib/`、`Cargo.lock` 均无变动，T-01～03 产物保持同源有效），T-04 复用 1520 的 `scripts/aace_aa_window.py`（显式 `--pinned-cores` 模式、`taskset -c 15-18` 绑定 4 颗同构 Cortex-X925 `performance` 核、单实例锁、500 ms 全程采样并如实记录 `external_observations` 与采样间隙 ≤2 s 校验）与 `scripts/aace_aa_stats.py`，完整执行 M（生成器 A/A 10 对 + AB/BA 10 对，分报 AAC 编译与端到端五模块断言）、D（A/A 10 对 + AB/BA 10 对）、Boot（AB 1 对）与 B（AB/BA 6 对，冷建 + 单批 + 四批 + 暖批）。所有原定 10% 主指标、5% 保护项与噪声门槛保持不变。

### 规范增量

无公开合同变化。保持现行 [AAC MIR lowering](../../specs/auto-ac/aac-mir-lowering.md) 的行定位、文本表示、预算和诊断，验证器与所有消费者保持独立。若须改变合同则停止相应任务并修订计划。

## 6. 测试设计

以下均待执行。T-01 以 [Gen1 指南](../../guides/gen1-build-modes.md) 和 1520 已核记录重建当前基线，T-02/03 提供下列拟新增脚本参数。所有临时路径绝对定位于本案 P。先单独制备，日常用例只读已绑定输入。新例和新增测试包装逐例实测 ≤10.000 s。原专项计量单列。

```bash
export P="$HOME/autostack/plan-artifacts/plan-1540"
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp"
cargo build --offline --locked -p ace-aac-gen1-conformance --bin prepare-gen1 --bin gen-next --bin abc-av-run
cargo build --offline --locked -p ace-aac-bridge --bin ace-aac-bridge
python3 -B scripts/test_aac_mir_text_index.py
python3 -B scripts/aac_mir_text_index.py --root "$P" --suite controls
python3 -B scripts/aac_mir_text_index.py --root "$P" --suite measure
python3 -B scripts/aace-module-dependencies.py --check --check-m8-isolation --summary-out "$P/summary.json" --graph-out "$P/graph.json"
cargo t ace-aac-gen1 ace-aac-frontend ace-aac-bridge --select-only --out "$P/selection"
cargo t ace-aac-gen1 ace-aac-frontend ace-aac-bridge --out "$P/frozen"
```

| 用例 | 实际路径和独立判据 | 关联 |
|---|---|---|
| V-01 | 普通 mir 与 mir-raw 分列。生成器、双模块、集合、文本、空表、单行、开关阈值两侧和文本负载。独立按原始 texts 行号首现序号重算每条文本引用，核索引命中、比较次数及零命中；旧件、错工具、错序号须被拒绝 | AC-01 |
| V-02 | 同值异行、同键异值、合成负行穿插、稀疏大键、乱序、缺行、跨 32768 页、空串、转义和 Unicode。小表/异常走旧路，缺行及错类型核第一诊断和位置；构造同类型错误序号并重算校验和，独立值断言仍须失败 | AC-02 |
| V-03 | 核 65536 总量与 8 MiB 边界两侧、fuel 足量及差一步、截止、取消、异常清理、失败后重开。原始与候选核首错、扣费、ABC 全字节含位置表、AV 验证运行、Bridge 对象与同配置 ELF。真实生成器发射前端五件逐字节，双模块 42→43→42，错误后不发布旧件。1520 文本 Bridge 已知缺口须重查，不能记成运行成功 | AC-02 |
| V-04 | 真实生成器固定模块、后端和预算，测 AAC 编译墙钟及从输入到五件断言的端到端。重建当前编译器源码，另列 Compiler、Boot 及工程 D/B。监测整机并发、重复、漏行、换臂、假命中、假冷建。受扰对全留并整对重放，不择快 | AC-03 |
| V-05 | 复审人在同树新目录重建代表性索引命中及回退，复算比较数和噪声，审全部错误路径、测试费用和未改消费者。合并按真实差异扩组，核平台、条件和包装内结果 | AC-04/05 |

[旧 aac1050_mir](../../../../tests/aac-syntax/tests/aac1050_mir.rs) 作为语义参照。固定组按 [test-groups.toml](../../../../scripts/test-groups.toml) 与实际平台核准入。ace-aac-syntax 的 Windows 先决件单列，Spark 用真实 Gen1、AV 与 Bridge 消费补证，未执行不计通过。若改动扩展到增量、门面或新增共享契约，先核范围并加入相应完整消费者组。

## 7. 验收标准

- AC-01 · work · V-01 同源和闭包逐项复核。至少一个真实工程有合法命中，索引和原路的每个选中序号一致。已知操作数、未知成本及实际未执行项分列。
- AC-02 · work · V-02/03 零错误接受、错拒、值差、字节差、首错漂移、预算放宽、残留和跨请求污染。只比较相同输入工程的输出，编译器两臂自身源码差异单列。
- AC-03 · work · V-04 按[路线 §3–4](../../design/strategy/v06-ace-performance-roadmap.md#measure)做同版 A/A 与交错 AB/BA。M 主指标预选生成器工程的 AAC 编译时间，含建表与释放，每臂至少 10 次。中位数下降 ≥10% 且超过噪声，端到端改善亦超噪声，编译器构建和峰值中位回退各 ≤5%。D 各类每臂 ≥10 次，B 每臂 6 次独立重建，单批、四批与暖批分列。分别报 P50/P90、最差、噪声、CPU/I/O、同时 RSS、内核峰、命中/实际跳过、对象与 ELF 大小及程序运行。没有可核收益可交完整否决，未完成不能判通过。
- AC-04 · review · V-05 独立复审逐项给证据，检查遗漏、临时绕过、编译告警、格式与规范影响，写 docs/reviews/plan-1540.md，修复后重新复审。
- AC-05 · merge · 冻结实际合流候选，重核 M9 交集、固定组并集、真实消费者、范围与排除，写 docs/reports/plan-1540.md，归档清理和路径对账。交付时按 covered_commit 检查整十回归，未获授权不得 stash 用户文件。

## 8. 执行步骤

批准后在 Spark 从已验 master 建 `~/autostack/.wt/lang-1540/auto-lang`、`plan-1540-dev`。登记同组依赖与唯一材料根 `~/autostack/plan-artifacts/plan-1540`，原树实施与复审，主检出只记计划和文档。依下列 ID 追踪。

- [✅] T-01 work · 接 1490 和 1520 T-03 结论。重建旧路及当前生成器，核 base_abc 文本行、预算和计数，登记门槛、原始命令和身份，V-01、AC-01。
- [✅] T-02 work · 接 T-01。先建真实正反例及小型差分核验，冻结关闭路径与计费行为，V-01/02、AC-01/02。
- [✅] T-03 work · 接 T-02。仅在 aac/mir/base_abc.at 实施有界索引和退回原路，核实双路径、消费者及恢复，V-01～03、AC-01/02。
- [✅] T-04 work · 接 T-03 和可复建的独占计量。执行 V-04，完整对照后给出保留或否决，AC-03。
- [✅] T-05 review · 接 T-04。独立复核 V-01～05，审查 Spec 影响并记录判定，AC-04。
- [✅] T-06 merge · 接复审通过。复核冻结并集及真实调用、合回 master、更新报告与路线、归档、守卫清理并登记回归，AC-05。

## 9. 复审记录

2026-12-30 · `stage: new` · PLAN-1540 r1 · `outcome: pass`（编制）· Spark 取号 `0e6faecfd6`。用户已指定中端优先，当前只核历史证据与源码。尚无候选实现、性能收益或独立复审结论。`next: work` 待确认本版 §1～8 后按该提交与计划 blob 开工。

### 2026-12-30 · 启动

`stage: work` · PLAN-1540 r1 · executing · T-01。用户已确认 `cc26f4909a` 的 §1～8（计划 blob `61388ba2ce365afb3edda409334ce2a16da25a58`），授权本会话独立实施、验证、复审、合并、清理，先中端且不干扰 M9。专树与唯一材料根见 §8，已登记在途与缓存，本案单一写入。基面 `2159fd7c70d946ea57bdea96c06b9e9b2f7af44c`，批准后仅 M9 文档更新。组内只读 auto-parser@58dfaa8437、auto-down@ec81459e1b，初始三树干净、无链接。保留主检出 auto-ape 和 time_shims.rs 改动。1520 在其原树另行预检，不占用其工具或重签历史件。原 900 s 与 3600 s 两种结果保持分开。

### 2026-12-30 · T-01 预登记，未改产品

- P/t01 用 gen1_modules、gen1_compile_modules、两个入口和 gen-next.rs 的 is_linux_platform_module 至 collect_reachable_std_modules 原函数生成联合 std 闭包，Linux 排除 ct_domains_win。Compiler 76 / Boot 92 文件，逐树 `find . -type f -name '*.at' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum` 得 `d861be94d028cace3aa491bb9e4fbf8abaeabef088c92f0692fcab00480d3d62` / `a7151e72c49e9bce044bec8a1a75828b3db8c137379c7fe64cc0cd7b0fcc9cd0`。base_abc.at 与仓内一致，SHA-256 `70500bb85ed70acd8197182104f78ef597668428e059ace56886939c280bf8d1`。materialize_auto_parser_auto_project 取同组 10 件、入口、4 std，根 `21abe46d0ba5f747073659bd1a66d1b81da706cba1d41eeed6bc64c8649d2ccd`。
- 冻结 **总文本条数 ≥32**，31/32/33 逐个验证。负行不入表但计序号，非负键非增，逆序整表退回，重复取首，查空走线性。两条 int List 各 ≤文本数 ≤65536（crates/av-core/src/contract.rs），最多 131072 个逻辑元素。核传参、跨页、首错和释放。ABC 解码合计 ordinal+1，另制观察版记录原始 row 和请求键，以首现对照。观察件不进计量。性能门照 §7。
- dev，CARGO_PROFILE_DEV_DEBUG=0，cargo build --offline --locked，aarch64 runtime-dev 三包 2.201 s，Bridge、Gen1、AV 等 93.134 s，保留上游警告。prepare-gen1 --mode debug --cold --cache-dir P/t01/cache P/t01/gen1 293.640 s，编译器 `8fd7ef186448a2eb3b020f72dcfd761f583424f6dc6f184206b0291ebc0906a3`，直通 AC、generated-auto-av、手写 0。入口 42 通过，用其直接跑完整生成器 27.781 s 退出 70，MN-COLL-TRAP code=22，live=0，无报告和 ABC，保留首红。直通与 hosted 额度不同，现有证据不判具体触发分支。
- 按 1515 路径一重新准入前代种子 `d0322cf68e806fb04f0b744d579da8e97b8b13cbf4900db6144b6c83c3478124`，副本重验 ARM64、generated-auto-av 和 AV 42，compile_auto_project 取 Linux、app、mir、2^41 WU、2×10^9 步与 900 s 原上限。按 1520 r2 的两包 runtime-dev 配方另制 target/index-runtime（2.112 s，Collections `965cef5701dee4595575ad1a8e98148ff66395fc15d380494d05cadfd5b6e129`），与直通 AC 原库分开。仅低优先级制备，尚无候选或性能结论。

### 2026-12-30 · T-01 基线与输入核查

- `plan-1540-dev@e20bc2a6c1`。cargo build --offline --locked -p ace-aac-gen1-conformance --example aac-text-census，4.153 s，工具 `aa9031242c6a71383640cd1f571ffadb76c4cbe91f25dc60f8868441fcb29018`。AV decode、verify 后逐函数核每条指令位置与文本 Const 的线索引。未改动 Compiler-1 由前述种子冷编，父编译 451.683 s，7899047 B 的双入口快照 `ad3975eb3c414d66956a44e8bdd54411e6bd0f4a23d8eaf7db650feb7b43fa71`，ABC 7139565 B `918db240e6c5947982970fe84ca93b7c06bb6df534dc0e3cfa95e7a2f9f43c9f`。读取 1.803 s，3828 函数、190572 指令、62761 Const、7443 标量、13751 文本、11861 次引用，按成功路径推算 **80295293** 次线性行比较。此数没有验证器扫描或时间含义。制备期间单独调整本案低优先级亲和性，不入计量。
- m8_c1_three_path_recovery.bridge_and_link_static_elf64，owner aac1054.gen-next，开发版 Bridge `24b99c0f398fb357754eb80cbb9f770791c1b2900173c7d857d55775245ee2fb`，hosted、180000 ms、LLD 23.1.5。原版 3831 个对象含启动器共 22174800 B，静态 ELF 13754048 B `cbd1bed0ad236ec67d3ea8842b01391f95e551262afbaa9de273b0f12e67ca8a`。观察副本仅改 base_abc.at（observer），ELF `292567f59ecfe5d6469193b5011577eaaa396ad9dac6ccb9a284a729c5c2a5e0`，两件均回报 generated-auto-av 且入口 42。
- 生成器命令为上述 compile_auto_project 和 aac-text-census，owner aac1508.auto-parser-auto。历史种子、未改当前首代、观察版分别 19.335 / 59.158 / 59.236 s，ABC 776043 B 逐字节相同 `7cccd57208567b198c47c04c9195c150eba4e04d5f93140b30b968dbe64f67c3`。以第一份静态链接，420 对象 2739816 B，ELF 2458664 B `0bd3829079036c2e12fdc97c0609279c2d5f19ddae3da8febca703d6eac61c0c`。run_auto_parser_auto_emit_aac 校验 SHA-256("abc") 与前端 5/5。原始行证据 `19eeb266fec9c693f6d746f0b8523566973ecc96d879f62d72519f6b16668891`，末余 fuel 1976692292，1728 行严格递减无重复和负行。独立首现表逐条核 1675 个请求，与 ABC 一致。旧路 1492395 次，按阈值预测 1675 命中、19789 次查询比较（不含建表，未计节时）。无缓存复用、无运行库预算变更。仅完成 T-01，未启用候选。

### 2026-12-30 · T-02 原路对照

- `plan-1540-dev@d8d8a99ad2`，尚未修改产品。python3 -B scripts/test_aac_{mir_text_index,text_index_controls,text_index_limits}.py 逐项运行 5/5、6/6、3/3，测试体合计各 0.010 / 0.001 / 0.010 s，整命令 0.058 / 0.089 / 0.086 s。脚本无隐式构建。离线 `scripts/aac_mir_text_index.py --suite controls --root "$P" --sha256 dba8d871997cd46eb9721b999b54b8220b5c19e77acdb93307006708f8bbf937` 用独立绑定的原件及观察件重新解码 13 组，0.248 s，包装 0.274 s。拒绝工具、输入、错误首序号。旧表、键、候选开关的差异分开。
- 源码集成 `scripts/aac_text_index_controls.py --case <case> --original <old> --candidate <old> --av <abc-av-run> --root <fresh>` 原版双路冷进程 19/19，按 scalar/single/empty/escaped/unicode/duplicate/before/at/after/raw/collection/wrong-ordinal/wrong-type/missing/edit/text-edit/recover/fuel-low/fuel 顺序，整命令毫秒 128/129/138/137/134/136/256/230/234/217/150/140/128/126/279/217/180/160/358。观察版 31/32/33 键各耗 32741/33770/34801 步。普通及 mir-raw 的 32 键 ABC 相同，后者耗 31941 步。33 键 34801 通过、34800 拒绝 resource.semantic 0 0..451，错类型 mir.type 0 0..75，未解析 bind.unresolved 1 29..42，错误无 ABC。双模块 42→43→42。--swap-text 1 0 及 Python 单字节变更重算校验，AV 仍通过，值 3→4，独立判断可检出。
- `aac_text_index_limits.py` 先从生产函数提取原始循环、扣费、截止和容量守卫。以种子编译、hosted 链接小探针，扩充版分别准备 0.090 / 2.175 / 0.519 s，单独执行 0.193 s，返回 42，74 次分配均释放。含重复、稀疏、乱序、负行、缺行 −61、页边界、总量 65536/65537。8 MiB 仅验证实际守卫与输入长度值，未生成整张 8 MiB ABC。取消后原路径重开、AV 核值一致 0.375 s。发现/清理在各包装内。23:13:27 +08:00 空档另查 1520，live-preview 3438112 与 M9 gen-next 3548644/3548645 等在途，预检 75，未开样本。

### 2026-12-30 · T-03 候选与真实工程，功能验证

专树 `e5da9578544c77e92e8d12d57b304f8b7feeea80` 仅改 aac/mir/base_abc.at。沿用逐行输出和原扣费，长度不足或关时不填索引。负行计序不入表，遇逆序将首键置 −1 整表退回。二分取降序左界，未命中仍经旧查找。手工核对 account、校验、位置、verify_base、截止、权限、运行库均未变。List 参数传递使用句柄（crates/native/src/closures_lower.rs、collections_lower.rs），探针中 callee push 修改在 caller 可见。不能忽略两条空列表及增长期的运行库成本。

- 核相同主体闭包，关闭 `a0d292ad65014d49d3ecbf65756b4435f2f19d898bd088d72d8f376904b1a207` 与开启 `7237e4a8a1c466add01364ebda359413de494cae70dc718f0aff8bcbbff649f5` 的源仅 text_index_enabled 的字面量不同。分别经 T-01 原路线冷建，父编译 254.555 / 255.940 s，编译器自身 ABC 各 7142631 B，SHA-256 前缀 c5c18ff00fae / b976e8797005，对象各 3834 件 22185440 B，静态 ELF 13759952 / 13759968 B，`478fa53f47707b28affa7f5728a8fe258ea56a79bf7a481312adda3a6341ea86` / `426d241605e0bb09b9a17fa8218898987c62ea01be93702165a09090a47d018b`，两个冒烟均为 42。编译器本身因源码变化而不同。
- 生成器工程原版、关闭、开启 ABC 均与 T-01 的 776043 B 相同。观察版前后行表、请求键和余量逐字节相同。独立走同配置 hosted Bridge 和链接，三次核对 420 个对象的名字、长度、内容摘要，清单 `c3be7f0eed35352d6adde768466661196d436e50012f54a9092485085a1027ec`。三份静态 ELF 逐字节同 T-01，经各自执行分别核前端 5/5。未宣称三代认证。
- 用 gen1-cycle/meter.py 对真实生成器独立跑一次资源诊断，各臂路径等长。顺序为原版、关闭、开启，墙时 59.404 / 59.986 / 58.034 s，用户 CPU 56.053 / 56.735 / 54.873 s，系统 CPU 3.152 / 3.170 / 3.142 s。读块 13936/312/0，写块各 1536。单进程，采样 RSS 与内核峰各为 164284/164472/164592 KiB。MN peak 138054846/138055310/138153614 B，managed_commit_peak 均 157881600 B，分配分别 189947323/189947325/189947325，释放逐项相等，live、guest、invalid 等均为零。三臂均完整执行，无缓存跳过。只说明资源数量级，非独占，读块、CPU 调度有差，不作为 M 或 D/B 样本。
- 定向开发 profile 复测 direct AC 开启件。重建制备器 9.029 s，冷建 294.051 s，生成编译器 `0e01d48784c7f59ea414aa052b83858788b5867d17ae9317e079d3ca2e455a5d`。42 通过，原生成器 27.448 s 同样退出 70、code=22、13911 次分配全部释放、peak=8665541，均未到文本编码成功。保留两次失败，未将 hosted 成功移记到 debug。

### 2026-12-30 · T-03 反例、实测命中与消费者

`stage: work` · r1 · `plan-1540-dev@1c8b02f1c1c16cdf3e89fffca95157f03d942f3d` · T-01～03 完成，V-01～03 对应 AC-01/02。没有正式测量结论。工作中另外进行了一次只读代码检查，指出预测命中不能证明实际命中、需完整计数和真实消费反例，已补证。该检查不算 T-05 独立复审。

1. **命中。** 在 P/t01 以原版、观察、开启、关闭、候选观察、候选计数六份独立源码（compiler、observer、on、off、observer1、counter）冷建。最后一份 counted_observer 在命中/回退处记录实际路径和键比较数，不参与计时。以 `scripts/aac_mir_text_index.py --suite controls --root "$P" --sha256 32bf1c7a7b096372deb9afb5d12bff7b8a15f6e7a81168196cfe4a052333212e` 复验 P/controls.json 绑定、六套 76 件完整输入及编译器、生成器和 12 项小样本，0.466 s，包装 0.493 s。原 T-02 的两路读取改用 --suite baseline。六路 ABC 一致，观察件逐请求复算首现与线序号。生成器原始记录 `d6f2e08516d1e0db802578b7287bdaebb576f7e8478fe7825b8ea051aeb482c1`，**1675/1675 真命中，19789 次查询比较，零回退**。31 行回退 31，32/33 行命中 32/33、比较 194/202。mir-raw 的 32 行同样命中。拒绝假命中、换臂、缺计数、错序号、残缺或重报 MN 统计。此处不含登记和释放成本。
2. **反例。** `aac_text_index_limits.py --source-dir <subject> --project <fresh>` 提取同一批生产函数，以已准入种子编译，在 8 MiB 检查处改用真实 256 页缓冲及 16 字节 sidecar，完整保留生产守卫。旧/关/开三次制备各 0.156+4.229+0.959 / 0.154+4.319+1.037 / 0.158+4.319+1.029 s。--probe 三次先跑 0.674 / 0.661 / 0.651 s，补完整 MN 计数后 0.393 / 0.384 / 0.390 s，均 42。覆盖 65536/65537、8388608/8388609、逐步扣费、已过截止、跨页、稀疏键、同键异值、负行与晚逆序。量级探针 peak 212790048/212790528/215936256 B，分配=释放 333/363/363。单看表探针，旧至开 arena_peak 从 16388096 增至 19931136 B。8 MiB 项检查真实存储上的实际判定，不称作 8 MiB 有效程序。另由 missing_key 在独立原版与候选测试副本、编码首条文本指令时注入不存在的键。--case key-miss / raw-key-miss 原始 0.268 / 0.263 s，锁首错后复验 0.260 / 0.223 s，均 mir.reference 0 0..437 且无 ABC。
3. **共用 19 例**（顺序见 T-02，逐项含包装，单位 ms）。原版对开启 217/206/215/228/229/229/431/443/445/389/241/223/209/224/475/339/320/295/707，原版对关闭 211/211/210/209/225/218/433/440/456/392/226/217/207/198/465/338/319/292/713。直通 debug 前后 602/699/702/698/1035/1029/5962/6184/6377/4857/1228/762/950/486/3521/1783/1585/1701/7441。四组 19/19 请求记录完全一致，含结果、ABC、报告与步骤。--compiler 取消后同路径重开，开启和关闭 0.738 / 0.743 s。额外 debug 首次在 0～3 核，成功段 5.953 s、取消 0.596 s，重开时到限，包装 10.181 s 红。保留原失败和产物，同 debug 编译器、32 行、原 10 s、原 oracle，空闲 CPU 6 重跑 7.578 s 通过。取消只证进程回收、无发布与重开，部分建表的正常拒绝由边界探针另证。离线三组 8/8、7/7、3/3，体 0.011/0.001/0.010 s，最长单例 0.009403 s，整命令 0.076/0.093/0.100 s，准备/发现/清理未单计。
4. **真实 SDK。** 两个 runtime-dev 原库不变，dev + sha2 单包 opt-level=2 编译 m8-aace-cli、prepare_m7_aav、prepare_m7_aa2r_native（178.360 s）。仅取本树 AA2R 直接制备到 ELF 校验及版本断言的部分另在 P/t03 生成专用制备器（4.337+23.650 s），未执行会构建 release 的 AA2R 自翻译固定点。三套 m8_sdk_package.build_sdk 与 validate_sdk_dir 各 1.143/1.111/1.147 s。原/关/开 SDK 摘要前缀 b70616e176ed / 1b00c18ecd64 / 8d95ea18764d。显式 m8-aace-cli --ace-impl=auto，均无 RACE 或 project-rs 回退。文本 run 0.510/0.493/0.545 s 得 42，build 0.501/0.495/0.497 s 同 ABC `ed7981ec2ce54008b9f5830267c57f470b12f04354ff0640518d1d77306d07f1`、均退出 3 bridge.capability，无 ELF，D-1520-01 保留开放。双模块 build --verify-run + 独立执行 1.493/1.462/1.522 s，42→43→42，三臂 ELF 各步同字节 4712/4816/4712 B。另用相同输出路径成功→绑定失败→恢复 1.469/1.448/1.482 s，首错 1 29..42，磁盘旧文件未被写入，失败收据未发布旧结果，恢复 42。
5. **检查。** 模块依赖及 M8 隔离 5.516 s，边 40/40，违规和缺项均 0。git diff --check、Rust 读取器 rustfmt --check 通过。python3 -B scripts/fixed-tests.py ace-aac-gen1 ace-aac-frontend ace-aac-bridge ace-aac-syntax --select-only 0.064 s，仅核选择。合流时须重核工具、三代输入、M4 回放、平台及条件过滤和 M9 实际影响，未执行组不计 PASS。

### T-04 待独占计量

`outcome: blocked`（仅 T-04 及依赖步骤）。23:33:05 +08:00 无本案在测任务时，在 1520 原树执行 taskset -c 15-18 python3 -B "$P/t04/check_long_window.py"（此处 P 为 1520 根）。0.022517771 s 后首样本退出 75，live-preview 3438112、3548688 和 1533/1535 gen-next 3556609、3556610、3561227、3561228。三次预检未消费新轮次或改写冻结事件。1520 的 12 分钟预检和已验共用方法就绪后才可做本案 M、D、B。未运行正式计量、最终并集和批量回归。不得依据单次诊断保留或否决。工作树与 P 按在途登记保留，不进入最终复审及合并。

### 2026-12-31 · r2 绑核计量修订与 1520 解阻

`stage: new` · `PLAN-1540` · `plan_revision: 2` · `outcome: pass` · `next: work`（T-04）。1520 r3 已合入主线并归档（`master@2e2f6e0afd`），解除本案 §10 对 1520 共用计量工具的阻塞。按用户 2026-12-31 `/goal` 授权与 20 核 Spark 绑核裁定，本案专树变基引入 1520 共用观察器与统计模块，在 `cpu15-18` 以显式 `--pinned-cores` 模式执行完整 V-04（M/D/Boot/B）正式计量，不放宽任何门槛与反控。

### 2026-12-31 · T-04 完整绑核计量、定量否决与原路恢复

`stage: work` · PLAN-1540 r2 · `execution_done` · 候选提交 `e85ecca370`（测量）→ 否决复原提交 `8de66b3de4`（`plan-1540-dev`）。

1. **受控计量与留痕。** 专树变基至 `master@41a8c37785`（`aac/`、`stdlib/`、`Cargo.lock` 零差异，T-01～03 `controls.json` 摘要 `32bf1c7a7b096372...` 复验全通）。新增 `scripts/aac_mir_text_measure.py` 与 `scripts/test_aac_mir_text_measure.py`（3/3，0.000s），接入 `scripts/aac_mir_text_index.py --suite measure`，固定 `taskset -c 15-18`（4 颗 Cortex-X925 `performance` 核）与显式 `--pinned-cores` 模式。全部历史试跑原样保留：
   - `$S/t04/m01`：首跑主进程直接执行桥接导致 Python GIL 阻塞观察线程（`max_gap_ms` 3.1–5.1s > 2s），3 对被窗口规则正确排除；改为独立子进程执行每臂（`a04491eaeb`）后全部采样间隙回落至 517–626ms。
   - `$S/t04/m02`（freeze `40b246eef4337925...`，`a04491eaeb`）：`M_AA` 10/10 与 `M_AB` 10/10 全部零排除验收；后续 `D_AA-01` 因断言拒绝退出码 `rc==2`（实为 `rc==1`）停止，已修正（`a0c65b5311`）并保留原目录。
   - `$S/t04/d01`：因 `D` 拒绝期望为 4 元组停止，修正解包并补单测（`f1cef76ab2`），保留原目录。
   - `$S/t04/d02`（freeze `4569edf1b1323798...`，`f1cef76ab2`）：`D_AA` 10/10 与 `D_AB` 10/10 全部零排除验收；后续 `Boot_AB-01` 实测宽退出 `0x4bdbfe1c`（低 8 位 28，与当前仓 `expected_boot_exit` `1272708636` 完全一致，原脚本硬编码了旧基线 `0x42f0ca5d`），改为动态读取（`e85ecca370`）并保留原目录。
   - `$S/t04/b01`（freeze `9e6b4f9f7a49d876...`，seal `ec2705991873825d...`，`e85ecca370`）：`Boot_AB` 1/1 与 `B_AB` 6/6 全部零排除验收并封存。三组（`m02`+`d02`+`b01`）共享完全一致的 `boot_id`、`cpu`、`controls_sha256`、`tools` 与 `closures`，合集 **47/47 有效配对、0 排除**，`verify` 正例通过且跨模式 `strict` 与篡改 `seal` 负控均拒绝。外部负载（`external_obs` 与 `peak_ext`）全程如实记录于各 `event.json`。

2. **实测汇总（A = 原版 `old`，B = 候选 `eon`，`pinned-cores` `cpu15-18`）。**

| 组/指标 | 配对 | A P50 | B P50 | dP50 | 噪声底 | A P90 | B P90 | 进程树峰 RSS (A / B) |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `M_AA/aac` | 10 | 72.572 s | 73.345 s | +1.064% | 2.156% | 74.413 s | 75.348 s | 164,336 / 164,320 KiB (-0.01%) |
| `M_AA/e2e` | 10 | 89.390 s | 90.072 s | +0.763% | 1.773% | 91.098 s | 92.131 s | 164,336 / 164,320 KiB (-0.01%) |
| `M_AB/aac`（主指标） | 10 | 71.249 s | 69.256 s | **-2.798%** | 3.011% | 72.809 s | 71.050 s | 164,326 / 164,426 KiB (+0.06%) |
| `M_AB/e2e` | 10 | 87.608 s | 85.507 s | **-2.399%** | 3.307% | 89.234 s | 88.301 s | 164,326 / 164,426 KiB (+0.06%) |
| `D_AA`（10 例） | 10 | 0.274–0.347 s | 0.272–0.341 s | -2.83%..+1.17% | 1.76–2.83% | 0.281–0.359 s | 0.286–0.351 s | 36,312–53,318 / 34,292–50,826 KiB |
| `D_AB`（10 例） | 10 | 0.273–0.346 s | 0.275–0.339 s | -2.86%..+2.00% | 1.35–3.86% | 0.281–0.373 s | 0.278–0.355 s | 35,842–56,006 / 37,648–60,674 KiB |
| `Boot_AB/cold` | 1 | 271.895 s | 269.703 s | -0.806% | 0.806% | 271.895 s | 269.703 s | 228,260 / 229,332 KiB (+0.47%) |
| `B_AB/cold` | 6 | 368.012 s | 362.476 s | **-1.504%** | 1.831% | 380.353 s | 368.425 s | 255,328 / 255,498 KiB (+0.07%) |
| `B_AB/cold_plus_1` | 6 | 370.729 s | 365.140 s | -1.508% | 1.903% | 383.009 s | 371.175 s | 255,328 / 255,498 KiB (+0.07%) |
| `B_AB/cold_plus_4` | 6 | 378.688 s | 373.079 s | -1.481% | 1.877% | 391.157 s | 379.626 s | 255,328 / 255,498 KiB (+0.07%) |
| `B_AB/warm_1..4` | 6 | 2.595–2.633 s | 2.565–2.602 s | -2.41%..-0.60% | 0.98–3.52% | 3.263–3.292 s | 2.667–2.776 s | 56,736–58,954 / 46,710–55,896 KiB |

3. **机械判决（AC-03）与原路恢复。** 候选在生成器上确已命中 1675/1675、将查表比较由 1,492,395 降至 19,789 且内存仅增 +0.06%、B 冷建未回退（-1.504%），但 `M_AB/aac` 实际净降幅仅 **2.798%**（约 1.99s，用户 CPU 降 2.10% 约 1.19s），远低于预登记 **≥10.0%** 主门槛且未超过合并噪声底（3.011%）；`M_AB/e2e` 降 2.399% 亦未超噪声底（3.307%）。`evaluate_decision` 机械裁定 **`retain: false`（定量否决）**。依 §5 第 5 条：
   - 已彻底移除 `aac/mir/base_abc.at` 候选代码，逐字节恢复为原版 `70500bb85ed70acd8197182104f78ef597668428e059ace56886939c280bf8d1`（`git diff master -- aac/` 为空）。
   - 复跑原路 19/19 源码对照（含 `fuel --steps 34801`）、`aac_text_index_limits.py` 原函数提取、`aac_mir_text_index.py --suite controls`（13/13，0.663s）、`aac_mir_text_measure.py combine`（47/47 复算 `retain: false`）、全部 4 组 Python 单测（8/8 0.011s、7/7 0.001s、3/3 0.010s、3/3 0.000s，全部 ≤0.01s）与 `aace-module-dependencies.py --check --check-m8-isolation`（0 违规）。保留离线对照与计量工具入仓供后续中端实验复用。

### 2026-12-31 · T-05 独立终审与 T-06 合入归档

- `stage: review` · `review_scope: final` · `outcome: pass` · 复核 `plan-1540-dev@8de66b3de4`，审查报告 `docs/reviews/plan-1540.md`（提交 `b965bb92ff`）。独立重跑 21/21 Python 单测、13/13 `controls.json`、18/18 新目录源码对照、边界与取消探针、M8 隔离及 47/47 原始数据零导入复算（31/31 指标零误差），确认 `retain: false` 与零产品改动；提示的 §9 表中 KiB 单位已在归档与报告中修正。
- `stage: merge` · `outcome: pass` · `plan-1540-dev` 无冲突变基并快进合入 `master@604eeae806`（仅含 10 个脚本/单测/审计器/复审文档，零 `aac/` 改动）。变基后受影响固定组：`ace-aac-bridge` 13/13 PASS、`ace-aac-frontend` 167/167 PASS（3 排除）、`ace-aac-gen1` 84/88 PASS（13 排除，4 项 `m7_c1_three_gen_certification` 因未单建 `$S/m7-c1` 按设计 fail-closed 拒入）。`PLAN-1540` 整十批量回归因主检出存在用户未提交 WIP（`crates/auto-ape/*`、`time_shims.rs`）记 `NOT_RUN` 且不前推 `covered_commit`。已沉淀 `docs/reports/plan-1540.md`、更新专项路线与中端设计并归档至 `docs/plans/archive/1540-aac-mir-text-ordinal-index.md`（`master@58033e2a32`）。守卫清理已完成（0 软链接）：移除 `.wt/lang-1540` 三棵工作树、已合分支 `plan-1540-dev` 与 `plan-artifacts/plan-1540`（1.5G），已更新 `.retention/policy.json`。

## 10. 待澄清事项

- 无。PLAN-1540 已完成定量否决、独立终审、合入与归档。
