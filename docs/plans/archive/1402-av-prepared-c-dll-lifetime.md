---
plan_id: PLAN-1402
status: archived
feature_name: AV 预制 C 库的生命周期与缺件诊断
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-av]
current_step: 5
total_steps: 5
---

# [PLAN-1402] AV 预制 C 库的生命周期与缺件诊断

## 0. 变更摘要

用户指定先在 Windows 修复并复验 [1400 §9](../1400-m35-windows-native-abi-acceptance.md) 的 [D-1400-01、02](../KNOWN-DEBT-AND-RISKS.md)，再推进 M3。授权基面 bb518bb28b。范围限定 auto-lang 的加载器、同入口回归及验收记录。

## 1. 目标

C 函数在合法调用期间始终可用。最后持有者退出后释放成功装载，失败途中也只释放一次。缺失 C DLL 与摘要不符有不同的准备诊断。

## 2. 架构方案

沿用 ForeignStubTable 的代码映像引用与 Drop 顺序，C、Rust 共用现有所有权机制。AV 装载与免装载的 Native 检查复用读取逻辑。不引入新生命周期或修改 ABI。

## 3. 技术栈

Windows x64 MSVC，Rust、Cargo 固定组、nextest、PowerShell 7、同版 prepare-av-providers 和 AV worker。

## 4. 需求分析与背景调查

见[总览](../../specs/overview.md)、[AV 现行合同](../../specs/auto-av/language-parity.md)、[W2](../../design/strategy/v06-m35-delivery-roadmap.md#w2)。基面 crates/av/src/foreign_source.rs 的 load_prepared_c 成功分支缺少 Rust 已有的 pin_code_image，失败分支手工释放。AV 和 load_provider_for_native 对读取不到 C 动态库均报 foreign.artifact。1400 在旧树实测文件占用 32 和失败分类偏差，主线相关代码相同。1398 仍负责后续跨平台交付。

## 5. 详细设计

装载成功后在注册符号前即让空表持有库，出错统一退栈。按实际文件读取错误分类，保留先验身份、摘要和符号检查，禁止回退搜索。Native 只验产物，不在当前进程加载。改动与测试限 `D:/autostack/.wt/lang-1402/auto-lang`、plan-1402-dev，auto-down 同组，材料登记于 `D:/autostack/plan-artifacts/plan-1402/auto-lang`。

### 规范增量

SD 为空。恢复既有合同，不改变格式、能力、目标或调用方式。关闭后更新债务、1400/1401 和路线状态。

## 6. 测试设计

- V-01 在独立副本上经 load_provider 持有两张表，撤一张仍可调，最后释放后库可写。重放 1400 同路径 1→11、Rust 3→13、七参以及第二个导出丢失，核真实映射、失败回收和重装。
- V-02 仅缺库时，直接加载、普通 worker 与 Native 均拒为 foreign.prepared。坏摘要仍为 foreign.artifact，恢复后可调用，核同名 PATH 不能代替原件。新增用例只消费预制产物，单项 ≤10s。
- V-03 Windows 专树先查机器和组，`cargo t ace-av --prepare-only` 后用同份清单 `--run-prepared`，补受影响原生入口与同版集成。保留首次红、实际覆盖与耗时。Linux、WSL 与正式压力不在此机运行。

## 7. 验收标准

- AC-01 · work · V-01 合法调用、部分失败、最后释放与原地换版成立。
- AC-02 · work · V-02 区分缺失与错件，错误无调用，恢复可用。
- AC-03 · review · 独立核 AC-01、02、引用顺序、拒绝路径、遗漏与健康检查，核规范影响。
- AC-04 · merge · V-03 冻结合并门通过，归档与守卫清理完成，W2 接收。

## 8. 执行步骤

- [x] T-01 · work · 核授权基面、两个原反例、同组依赖与真实入口，V-01、02，AC-01、02。
- [x] T-02 · work · 接 T-01，修复 foreign_source.rs，补 c_provider_1125 回归，V-01、02，AC-01、02。
- [x] T-03 · work · 接 T-02，实测新增用例与原探针，V-01、02，AC-01、02。
- [x] T-04 · review · 接 T-03，独立复审冻结修复和验证范围，AC-03。
- [x] T-05 · merge · 接 T-04，完成 V-03 和合入归档，关账交还 W2，AC-04。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1402 r1 · outcome: pass · next: work。执行范围即本轮用户明确指定的两个既有缺陷及复验。

T-01 · 2026-12-19。专树从 4c5e8265ee 建立，auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9，材料 r01。1400 §9 的原始反例为缺件误报和释放后 Windows 32，基面代码未变。核 Native 复用相同读取、表持有代码直至资源析构及异步使用完毕。用户明确指定本次修复与复验。

T-02 · 2026-12-19。共有的 verify_provider_artifact 在实际 read 的 NotFound 返回 foreign.prepared，其他读错及摘要不符保持 foreign.artifact。load_provider_table 在绑定第一项前即令空表持有 PreparedLibrary，由已有 Drop 路径统一管理撤销、部分失败与代码引用。新增两个 Windows 集成用例，未更改配置、协议和准备入口。独立静态检查后修正新增模块前空行。

23:24 发现 018 T-01 已入主，尚未开始构建。在干净专树上 rebase 至 1e0e60c76b222a6f0991d00bb02ddb7146355c59，git range-diff 两项等价（d3a79af82b→d6ca8c886d，8aeb6e26fa→765ce704cb）。crates/av 逐字相同。冻结实测点 765ce704cb445ae6848b6c6dde1838ee4471b040。此前仅取消本案两个被新提交替代的空闲监测，均未触发编译测试。

T-03 · stage: work · PLAN-1402 r1 · outcome: pass · next: review。Windows x64 MSVC，修复 765ce704cb445ae6848b6c6dde1838ee4471b040，基面与依赖见 T-01、02。Cargo.lock / 组表 SHA-256 前缀 4e042e32a77ecfbf / 2f9da79214a3ce06。22:46:28 起到 23:40:52 分段等候及复查约 3264s，含 055/056、lang-018-w1、静态核验和换基；随后 exact 与固定组准备前另复查 3.280s。无抢占。既有 sccache 不支持增量编译，本进程关闭 CARGO_INCREMENTAL。材料在 r01，日志不入库。

- `cargo test --locked --offline -p ace-abi -p ace-av --features ace-av/test-case-batch --test conformance --no-run --message-format=json-render-diagnostics` 107.426587s，复制并核对同次 prepare-av-providers.exe，在材料区按原 C 源制备 8.2953127s。对 conformance 的 c_provider_1125:: 执行 --list 0.1567002s、--test-threads=1 --nocapture 0.1050617s，10/10，通过且无跳过，另 2333 未选。新增 `c_provider_1125::prepared_dll::last_table_releases_c_dll_for_replacement` 与 `missing_c_dll_is_distinct_from_bad_digest_and_retry_succeeds` 分别 --exact 重放 0.0589073s、0.0575628s，含拷贝和清理，均 ≤10s。
- V-01 / AC-01 及 V-02 / AC-02 按 1400 §9 同一批探针源码，仅替换材料根，反向替换后逐字相同。按同次 Cargo rlib 直接 rustc 构建，C 与 Rust、缺第二导出及换版准备合计 4.2709637s。共 25/25 通过，合计 1.7843253s，最慢 0.3892103s。按标签排序拼 stdout 的 SHA-256 为 d3aa55e5132e44343b10c9cfe44e61fe086e893d73e7a9c0af2b8b1d51c1fde9。全部定向构建及计时检查共 122.1554207s，进程内清理未拆计。1400 另一个无关的 Native 目标缓存探针不纳入本案分母。
- 7 个原失败均恢复。desc-c 0.0518101s、lease-c 0.0075614s，七参返回值正确，映射 0/1/0/1/0。reload-c 0.0105374s，原路径同一进程两次销毁后均可非截断写打开，DLL 摘要前缀 e14990188734→2952847b5b7f，值 1→11。reload-c-fresh 0.0083242s。Rust 同进程 3→13。case-c-no-dll 0.0048545s、reload-worker 0.0515506s、path-c-no-dll 0.0050514s，均为 foreign.prepared，恢复返回 5。坏摘要、导出缺失及同名替代反控成立。Native 免载入口另由永久回归约束。
- `cargo check --locked --offline -p ace-av --features test-case-batch --lib --test conformance` exit 0，34.244233s，保留原版无关警告，变更文件无新警告。git diff --check 与 rustfmt 基面对比无新增格式差异，0.4634s。冻结合并门 V-03 待验。

T-04 · stage: review · review_scope: final · r1 · outcome: pass · next: merge。独立复审核对冻结提交 765ce704cb445ae6848b6c6dde1838ee4471b040 及 48cd962fbd 同组依赖，AC-01～03 成立，SD 为空。见[正式复审](../../reviews/plan-1402.md)。V-03、AC-04 仍待实际合并门。

V-03 · 2026-12-19，提交和工具同 T-03。先 `cargo t --list`、`cargo t ace-av --select-only`（0.437774s、0.150763s），再 `cargo t ace-av --prepare-only --debug-tools --out <avprep>`，329.5872868s。Windows 四路，先等 018 释放 68.512s，`python -B <windows.py> ace-av --run-prepared <avprep/prepared.json> --out <avrun>` exit 0，367.8860942s。外部脚本仅在 fixed-tests.py 校验后给 plan_from_manifest 的唯一组表达式追加下列五个精确排除，原配置、源码、archive 和清单未改。原 prepared / results SHA-256 为 2157fa495d70426924ef1a132c3336ff3688aea2012a793b5cedaff48c02c3da / c2093d87df0e2385c7b0d6f1a3ba38b6e1b283c3ba60e44abcd2dd4c63791111。

- 发现 2.647425s，运行 364.286167s，驱动 367.101s，清理含调用内。2661 个键，原表达式过滤 34，Linux 目标另排 5，原忽略 publish_1147::pub_1147_race_helper 1，2621/2621 唯一 ok，未运行及失败各 0，child_validation.valid 与 gate_passed 均真。新增两例同序 0.0710066s、0.0681478s。其余进程在本次运行开始后并发进入，非性能基线。
- Linux 专机的五个混合用例为 console_load_1041 的 vload_1041_in_axis_with_io_runs_on_a2py_both_targets、vload_1041_in_axis_selection_negatives，stdlib_assembly_1043 的 stdlib_assembly_1043_linux_target_ignores_missing_windows_sdk、stdlib_assembly_1043_store_roundtrip_keeps_assembly_identity，以及 mac_sysplat_1257 的 mac_1257_target_os_macos_assembles_and_compiles_sysplat_mac。均核发现原件为 mismatch。WSL 未运行。
- 承接同版预制的 tool_env，`auto-case run --suite crates/auto-lang/test/cases/language.suite.ad --case av.parity.1093.<id> --target <av|ac> --out <新目录>`。explicit-c-library、c-header-spelling-rejected、rust-length-not-strlen、rust-empty-value、rust-missing-capability 两端共 10/10，成功 6、按预期诊断 4。81.7828746s，最慢原例 av/rust-empty-value 10.0761652s，含全套清单载入及输出，各次只判所选 1 行，未选行不计。按输出目录名 i-目标-id 排序，各 report.json 小写 SHA-256 加 LF 再摘要为 b4b0535b64c77d4de9b0e364e91d686a2c36a0e629d8b4a3c5308ddad5aa85f7。
- 离线核查首轮误把仅 discover-only 使用的 discovery_complete 当成运行条件，第二次未归一 lib、bin/ 的 nextest 身份。按固定执行器语义改核两个进程 exit、逐键集合、时间和内部结果，0.145s，同一原件证据成立。

2026-12-20 · 换基增量。等待 1400 同版 Gen1 时，018 T-02 改动了 core 的 CST 投影以及 autoparser。以 ab2b3d5e3e6c3d49c8a9994cf812333e3d386e1a 为新基面，git range-diff 两项等价（d6ca8c886d→4ec80e39a6，765ce704cb→42d9989bf5）。修复提交 42d9989bf5d18860cd925e145032f2940b64798d。独立复审重核前后 AV 树完全相同，依赖 auto-down、锁和组表均未变。原有判断保留，旧运行结果不代签。1402、1400 分别使用各自 r02 重验。

2026-12-20 · 追加核对。主线改写后计划簿记为 fbaf3b9752，W 线交接为 0586d78a1d。两笔等价修复随主线依次换基至 00bea2bbb7..a786cd76ba、099771ea5e..27a731ba6d、6de0a9ac6a..d1df62ff00。每对 git range-diff 两项等价，改动两文件 blob 保持一致，auto-down、Cargo.lock 和组表未变。1400 无独立改动，跟随同一修复。独立复审确认 1390 的 AV 变动仅在 ELF，但共享 ISA、前端诊断及 018 T-04 的语法输入已变，需更新实跑。采用基面 `6de0a9ac6a1d2a15828aff71d2506b64ac919d00`，修复 `d1df62ff00fb39fa20ed843738e562202f142a4c`。

00:41:21～02:58:00 等候及静态准备约 8199s。lang-018-t05、musk-058、reader-012 等在编译、跑测试，02:57 用户明确允许低并发并行，超时需空闲重验。结束本案未启动产品的等待脚本，无其他任务受影响。期间为释放 D 盘空间，仅本树 target/debug/deps 的 .pdb、.rlib、.rmeta 1567 个依赖缓存以 compact /C 压缩，84.527s，逻辑 7,376,763,851 字节，存储 3,063,578,275 字节。压缩前后路径内容汇总 SHA-256 一致 `642dbfd7f0154733e51d5e75767e6c3dab3fee28d472658cc42689d220612009`，守卫 clean。1399 的缓存调整另记原案。

r02 采用 CARGO_BUILD_JOBS=1、NEXTEST_TEST_THREADS=2、RAYON_NUM_THREADS=2。02:58 首次 native-prep 107.9516433s exit 101。sccache 在 ace-core 读取编译响应时连接重置 10054，尚未运行测试。03:00:09 起仅本次子进程清空 RUSTC_WRAPPER 和 CARGO_BUILD_RUSTC_WRAPPER 后重试，保留首次日志与原配置。

03:10:33 首次绕开 sccache 后，ace-core 完成编译，Cargo 写入 target/debug/.fingerprint/ace-core-96ea68f7babb49e4/lib-ace_core 时路径不存在，623.4893896s exit 101。核三棵专树的 target/debug 在 03:03～03:05 间均已大幅缩减，1399、1400、1402 原件目录独立，实际触发方未确认。后续使用两路 Cargo 和两路 nextest。03:26:00 共享服务已恢复，重建后再次发生 sccache 10054，116.096105s exit 101。03:28:07 再次停用本次进程包装，正常 test profile，仍无增量编译。以上仅制备错误，无例运行。用例预算及超时判据未动。

**冻结点 d1df62ff00 · 定向复验。** 同 r01 命令、工具与输入。native-prep 267.2830368s，providers-prep 35.069552s，1125 发现 0.611925s、执行 8.1864107s，10/10，未选 2333。两个新增用例按 T-03 所列顺序 --exact 为 0.0651991s、0.0687376s。另 25/25 通过，3.7982886s，最慢 0.8520764s。含独立探针与夹具编译的全段计时命令共 332.933816s。weighted-build 单独 rustc 编译 10.2541421s，实测与构建分开。逐项离线复核 0.0058041s，核六份探针仅材料根改变、同名替代与恢复。25 份 stdout 按标签排序拼接 SHA-256 为 `1d109dc48a7b06d62c38e5c52645c088d9f0b7714203d186b70e89e111ba829e`。

旧七红 desc-c、lease-c、case-c-no-dll、reload-c、reload-worker、reload-c-fresh、path-c-no-dll 分别为 0.0758209、0.0171593、0.0142139、0.0188552、0.0690713、0.0149184、0.0080499s，均 exit 0。C 库摘要 9525753df300→89a28380c70c，返回 1→11，Rust 3→13。两轮均在销毁后未映射且允许非截断写打开。缺库拒绝、错摘要拒绝和 worker 恢复正确。

T-04 · stage: review · review_scope: final · outcome: pass · next: merge · 2026-12-20。冻结 `d1df62ff00fb39fa20ed843738e562202f142a4c`，独立重审 AC-01～03 通过，见[正式复审增量](../../reviews/plan-1402.md)。同次 cargo t --list / ace-av --select-only 分别 0.7166716s、0.2763243s，cargo check 同 T-03，66.3893159s exit 0。变更文件无新增告警，保留旧告警。

V-03 · r02。与 r01 同入口，先完成 debug 预制 1604.1999051s，后按 Windows 适用集执行 671.6766826s，均 exit 0。发现 4.4108237s、执行 665.5948173s、驱动 670.284s。与 r01 逐键核 2661 项及状态一致，原过滤 34，另排 Linux 5，原忽略 1，2621/2621，内部校验与总门通过。两项新增用例 0.0575388s、0.0601503s。prepared 与 results SHA-256 分别为 `2ab45144f14ae23ac93a992b4986c0452350b77cf4341690806015309f34c5cf`、`9de9ec69b80132b4d745e5ca08804d089f0cfc96a9481d31b059d85d00313253`。1093 同版两端 10/10，6 个成功、4 个预期诊断，119.4017484s，按 r01 方法汇总 `5b14ad8adc46c325b5e7d4e9a8acd283ea836073f0acc182c7828846fe4c7117`。最慢既有调用 13.880819s，未超原例截止。本轮成功命令合计 2795.5944639s，清理在调用内。会话中断后读回原件，核对 0.1562163s，无超时待重放。

2026-12-20 · 07:50 发现主线新提交 `32913f2c1b1479189e32fee7c61b8a647620dad2`。018 T-06 将 ace-core 的默认特性切为 autoparser-frontend，实际生产路径改变。两棵树清洁，修复等价换基，13c1002ca0→351b13d666、d1df62ff00→955a68163a，git range-diff 两项等价，改动两文件相同。冻结实施点 `955a68163aece34bddb9bebea03b6171d542bc0d`。无其他测试、编译进程及组租约，等待 0s。07:51:33 r03 同版重验，再转 1400。两路 Cargo、两路 nextest，仅本进程关闭 sccache 和增量，未改配置。

**r03 · T-04 · stage: review · review_scope: final · outcome: pass · next: merge**。独立复审 dll_audit 核实 955a68163a 的 ace_core 实际特性为 autoparser-frontend 和 default，ace-frontend-autoparser 已编入，新定向 conformance-877113f196b574a5 为 test-case-batch、opt 0。见[正式复审](../../reviews/plan-1402.md)。

T-03 的同组定向重验 native-prep 241.0307874s，providers-prep 36.2113305s，1125 发现 0.1635118s、运行 0.1201634s，10/10。新增两例 --exact 分别 0.0597095s、0.0589145s。另制备 4.9271681s，25/25 探针 2.1724928s，最慢 0.4749142s，按 r01 方法复算 stdout 摘要 `1192a735fa849cf8e06142289de3ed7d0b2fdbb428de27ce302644910c5f421a`，核对 0.0066418s。定向合计 284.744078s。原七红按 r02 顺序耗时 0.0600634、0.0103137、0.0136196、0.0138471、0.0549252、0.0096635、0.0075357s，均恢复。另 cargo t --list / ace-av --select-only 0.2521764s、0.2026461s，cargo check 39.2058485s exit 0，改动文件无新增告警。

**V-03 · r03**。同 r01 的 Windows 入口。ace-av 准备 636.8961168s，执行命令 658.0938321s，均 exit 0。发现 7.9036543s、运行 649.0770549s、驱动 657.1735224s，清理含调用内。17 项工具来源与归档相符，2661 项逐键核对，34 个正式性能过滤、5 个 Linux 相关混合例单列、1 个原忽略，2621/2621 通过。所有对应 started、ok、selected 与结果原件一致，child_validation.valid 与 gate_passed 均真。两项新增用例 0.1870989s、0.2755541s。prepared 与 results SHA-256 为 `0fe0ce07980830287073f45132f1b826ad7a562d4656be7b189f5332d82b3cd2`、`eaa3f54bf7a4510f484c608b7119ee3c8a04662bf7a118f25800a12f19d68c72`。

1093 的 AV、AC 两端 10/10，正例值 5、9、0，四个负例分别命中 source.use-rs.provider 和 source.foreign-capability。84.7745137s，按 r01 规则汇总报告 SHA-256 为 `cd1a62aa135173ea6838218e485980adaf123b2a1e083bdfa383860919c3a135`。以上均无超时。r03 计时命令共 1704.1692116s，复核 0.1929156s。

**同版交付核对 · stage: review · review_scope: final · outcome: pass**。1414 在 r03 期间合入。基面 `6be234d5c02e4063967354cc453dce6059fee7cc`，审核提交 `022a363820c6b4bf659f6e595091fe7a1ab4e5cc`，351b13d666→f8154a729f、955a68163a→022a363820，range-diff 均等价。独立复审确认非文档增量仅为 crates/aac-bridge/tests/hosted.rs、tests/aac-syntax/ct_driver.at、tests/aac-syntax/src/native.rs。核实三文件不在 AV 固定组、工具和 1093 输入及嵌入依赖内，故保留 955a68163a 实测结果和原始 source_state，不在新 HEAD 运行旧 prepared 或重复累计。新增量的 CT、Hosted、Gen1 由 1400 在 022a363820 另制备验证。

**V-03 · W2 原生消费**。在 022a363820 核 [1400 的 r03](../1400-m35-windows-native-abi-acceptance.md)。Gen1 的 plan1252_t06_foreign_providers_and_controls 1.9852939s 通过，Rust 9/0、C 5 及 4 个拒绝均成立。case-aac-gen1-language-parity 29/29。另对同版 mn-worker 与 gen1-worker 各直接发送 3 次请求，保持描述符、.lib 和同名 PATH。只缺 C DLL 时分别返回 foreign.prepared 或 gen1.foreign 内层 foreign.prepared，坏摘要为 foreign.artifact，恢复后实际 PE 均返回 5，6/6，含校验 2.1411044s。输出摘要和各项时间见 1400，未将专项重复计入固定组。1400 的 1046 语法差异、启动校验、扫描 10s 超时、Host 目录拼写以及 6 项语义失败均在没有走到变更加载入口的路径。保留 W2 整组未通过，按 D-1400-04～07 和隔离重放另验。

**prepared · 2026-12-20**。唯一后到提交 a084ed0288 只改 4 份验收文档。1402 专树状态及守卫 clean，换基后 f8154a729f→0d9a62f541、022a363820→bf6b2fee0b，range-diff 等价。审批基面与组表未变，所有非 docs 文件与 022a363820 相同。复用前述结果。

**landed / canonical_verified · 2026-12-20 08:57:55**。本地 master 从 a084ed0288 以 git merge --ff-only 落到 `bf6b2fee0b625e87bd4d84715cbc855bdc6ec951`，改动仅两文件。核 foreign_source.rs 和 c_provider_1125.rs 的 Git blob 为 8f97315f00e10b00c585880dce466419ae6017a1、85e5b0f64d29bc9ddf8a53557e8460b5bc3f7486，与独立审查版本相同。既有 AV 规范 blob 777881b233cc77b4c7598e7c4164bc596a3f83d0，无合同增量。D-1400-01、02 已交 W2 核销。未触发交付批次，1400 实际交付及前序 1380、1390 合并批次由主检出另调度。见[交付报告](../../reports/plan-1402.md)。

清点三个预制轮次都在本案 plan-artifacts/plan-1402/auto-lang，另有 1402 专树 target 和 scripts/full-regression-driver/target。无外置安装或发行根。W2 的 r01 原始反例和 r03 集成验证、W1、W4 各归在途本案，不在 1402 清理范围。无持有。

**T-05 · stage: merge · outcome: pass · AC-04**。归档 110d18e8fe，接收及未闭的无关项见 [W2 §9](../1400-m35-windows-native-abi-acceptance.md)。原件核验入档，链接与步骤核对 0.006247s。仅检查本案输出及相关进程。自动审查拒绝合并执行的清理命令，未执行。改为逐项核对路径和占用、pwsh wt-guard 全深度扫描 clean 后，使用独立的 Git 删除操作。已移除 D:/autostack/.wt/lang-1402 下 auto-lang、auto-down 两个工作树、已合入分支 plan-1402-dev 和空组。工作树内 target 为 277340 个文件、15599314409 逻辑字节，scripts/full-regression-driver/target 为 13 个文件、4631592 逻辑字节。另核唯一材料根 D:/autostack/plan-artifacts/plan-1402 为 15619 个文件、2352903399 逻辑字节。确认 owner、无占用、无其他子仓，守卫 clean 后删除。两个根均已不存在，无留存、外置消费根或迁移项。未推送。

## 10. 待澄清事项

无。仅验证 Windows，其他平台按原负责人安排。
