---
plan_id: PLAN-1417
status: archived
feature_name: Win64 COFF 未初始化节的 A09 恢复
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-ac/linux-native-platform.md]
new_spec_components: []
touched_goals: [ac-native-target-identity]
affects: [auto-ac, auto-av]
current_step: 6
total_steps: 6
---

# PLAN-1417 · Win64 COFF 未初始化节的 A09 恢复

## 0. 变更摘要

用户要求先修 D-1399-01 并复验原 43 项，通过后修复 [D-1385-01](../KNOWN-DEBT-AND-RISKS.md) 并继续 M3 Windows 验收。前置已由 [1416](../archive/1416-aac-baseline-identity-reconciliation.md) 完成。

## 1. 目标

让实际 Windows AMD64 可重定位 COFF 的纯未初始化节能从 A09 恢复，保留所有真实文件窗口及重定位、符号、字符串表的结构检查。交回 [W2](../1400-m35-windows-native-abi-acceptance.md) 和 [W4](archive/1401-m35-windows-milestone-signoff.md)。

## 2. 架构方案

在共享格式检查器中区分无文件数据和实际声明的文件窗口。只改变未初始化数据的判定，沿用已有 COFF 身份与错误类型。

## 3. 技术栈

Windows x64 MSVC，PowerShell、Rust、cargo t。Windows 原号 1406 改为 1417。以下在途工作树、分支和材料沿用原物理名称，按本案及基面 `25d0ae1ffa` 核对。D:/autostack/.wt/lang-1406/auto-lang，plan-1406-dev，同组 auto-down，材料 D:/autostack/plan-artifacts/plan-1406/auto-lang/r01。低并发并行，超时空闲复验。

## 4. 需求分析与背景调查

参照[规范入口](../../specs/overview.md)、[旧 COFF 条款](../../specs/auto-ac/linux-native-platform.md)、[1385](../archive/1385-m35-ac-native-target-identity.md)、[W2](../../design/strategy/v06-m35-delivery-roadmap.md#w2)、[微软 PE/COFF 节表说明](https://learn.microsoft.com/en-us/windows/win32/debug/pe-format#section-table-section-headers)。1400 r04 bss4 实测 569 B AMD64 COFF，.bss 65536、原始指针 0、标志 c0100080，写入成功，重开读取被原始窗口检查拒绝。微软说明纯未初始化节的数据指针及大小宜为零，当前对象发射器在大小字段记录分配量。以实际产物为兼容范围。生产 console 不走单元缓存，探针用对象内容摘要作为独立测试指纹。

## 5. 详细设计

- 核 crates/av/src/coff_admission.rs::check_coff_relocatable、crates/native/src/cache.rs 的 A09 两个读取入口、typed_session 与 typed_pipeline 的既有消费。
- 只在原始指针为零且内容类型位仅为 IMAGE_SCN_CNT_UNINITIALIZED_DATA 时，不把大小解释成文件窗口。标志位与节名相互独立。非零指针、实存数据、混合内容、表内与越界窗口仍按原规则。不能跳过同节重定位或后续表。
- 在 crates/native/tests/cases/cache_tier.rs 增加生产发射和 A09 冷写、重开、按键及按 ID 还原检查，覆盖独立坏件与原件重读。保留既有控制。不得改变格式版本、生产路由、指纹、预算、Windows 原始样本或 Linux/WSL 边界。

### 规范增量

SD-01 · docs/specs/auto-ac/linux-native-platform.md 的旧 COFF 边界一段，由“不豁免”更新为上述有限兼容条件和 console 生产边界。AC-01、02、04。无 ELF、目标、链接或 ABI 变化。路线和验收状态单列维护。

## 6. 测试设计

V-01 复用 1400 r04 精确源码和原件摘要，在本案同版重放，核初始拒绝和修复后实物逐字节恢复。V-02 原生回归覆盖有效无原始数据、非零指针越界、表内、混合位、重定位越界，核首败与同版合法邻例。V-03 在冻结提交以 cargo t --list、--select-only、--prepare-only --debug-tools 和受核验的 fixed-tests.py 归档入口跑 ace-native 与 ace-av 的 Windows 适用集，按 1400 r04 精确排除 13/5 个跨目标样本，另保留性能和原忽略。核完整组子记录。补验 case-ac-language-parity、Win64-v3 错轴及损坏件、auto-test-cases 43 项。V-04 独立复审、合入和回交各线。均待执行，实测见 §9。

## 7. 验收标准

AC-01 work · V-01、02。真实对象重开可读。AC-02 work · V-02、03。越界及错误状态准确拒绝，原件未受损，原生和 AV 消费无回归。AC-03 review · 独立复审差异、告警、证据、新增单例 10 秒门与 SD。AC-04 merge · V-03、04。冻结并集、更新规范、交接、归档与清理。

## 8. 执行步骤

- [x] T-01 work · 核失败原件、生产边界和 Windows 选择。V-01，AC-01。
- [x] T-02 work · 接 T-01，增加真实对象回归及严格反控，确认原失败。V-02，AC-01、02。
- [x] T-03 work · 接 T-02，修复 COFF 检查并核定向反例。V-01、02，AC-01、02。
- [x] T-04 work · 接 T-03，固定组和真实消费者复验。V-03，AC-02。
- [x] T-05 review · 接 T-04，冻结提交独立复核。AC-03。
- [x] T-06 merge · 接 T-05，核冻结门、SD-01、W2/W4 和清理。V-04，AC-04。

## 9. 复审记录

2026-12-20 · stage: new · r1 · outcome: pass · next: work。已获用户明确授权。前置 1416 commit 3167f093cf 已核原组 43/43。

T-01 · 2026-12-20。前置 PLAN-1416 已合入，归档后 master 为 `853e8b1468e1726d111120c5b0d2bc26bbead647`。本案专树基面 `25d0ae1ffaeb961f20397f36c4292de44a7ebb82`，auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9，已登记唯一材料区。对比 1400 r04 的 bcaa0f2661 至基面，非文档只有 1416 的五行 TSV。核实 1400 的 bss4.rs 与原始 COFF、失败消息、同版生产语言正例。A09 的 get_unit_coff_with_id 及 get_unit_coff_by_id 都从 admit_payload 调用共享 checker。typed_session 的历史命中和 typed_pipeline 的 wrapper 也经过该门。console 不使用单元缓存，测试从 emit_console_unit_coff 取真实物，使用内容键，未借用不支持 console 的普通指纹逻辑。

实跑前机器有其他仓任务，按用户裁定低优先级编译 2、串行定向验证。cargo t --list 与 cargo t ace-native ace-av case-ac-language-parity auto-test-cases --select-only 各 0.4889875s、0.2297733s，exit 0。准备按 1400 r04 的原始名单核 Windows 适用项，保留 Windows PE 孪生例，严格排除 Linux/WSL 和正式性能。

T-02 · 专树先提交新增回归 `94b64858579885bb4c10d5952e4f616beae622d1`。从 1385 的 main.at 复用 `print("plan1385\\n")` 与 return 42，console_compile → console.stdout 授权 → split_units → emit_console_unit_coff。以 content_hash 为测试指纹，冷查无命中，写入并关闭后重开。cargo test --locked --offline -p ace-native --lib --tests --no-run --message-format=json-render-diagnostics 445.4440956s。取本次 conformance 测试程序 --list --exact 0.1340613s，仅 1 项。--test-threads=1 --nocapture --exact cache_tier::mir_native_cache_console_bss_restore_keeps_file_windows_checked，0.1480862s，exit 101。真实重开在 get_unit_coff 报 Admit("coff", "coff admission: malformed object (section raw-data window overruns the object)")，与 1400 r04 按 ID 读取的首败一致。原样本以外 290 项过滤。

T-03 · 冻结提交 `6b71148cfc1bdc002a99978bd2584cc01f6d666a`。仅原始数据窗口检查增加 zero_fill 条件，指针零且内容位掩码 0xe0 恰等于 0x80。两份 Rust 源经 rustfmt --edition 2021 --emit stdout 比较无差异，0.2520101s，git diff --check 干净。SD-01 同步更新当前约束。再次编译同一入口 17.3675691s，取本次唯一的 ace_native、ace_artifacts 及需要的 ace_av rlib，以 rustc --edition=2021 -L dependency=target/debug/deps -C linker=rust-lld.exe -C link-arg=/STACK:33554432 核两个同源样本。除显式首败均 exit 0。

- V-01 · 1400/r04/bss4.rs SHA-256 `8ac45d476adb0550100824440f156c4f55ea2e25a678593bafc5b5b51bee25cc`，构建 0.9703227s、执行 0.1887211s。同一 569 B、三个节，.bss 大小 65536、原始指针 0、标志 c0100080。实物 SHA-256 `32bfcb9c17245e6a298818df67303773b1f31c5eaed9bcc0469869aff3cff249`、ID artf537406d952fbeefe6edaeed44e9db1aea60e35bb12e54008ed2b2a6b826f72e 与首败相同。重开后按 ID 逐字节相同，bss4.log SHA-256 `959ffdb794daee4889c717a26de790b1864d0d689cf957f915923d33efb63751`。
- V-02 · 同一回归 --list 0.0147798s，--exact 0.3558291s，1/1。原件按键和 ID 读取，改名仍通过。每个坏件独立建库、重算外层校验，按键和 ID 两次查验。指针在末端或节表内、最大 u32、缺标志、混代码或初始化数据、越界一字节、重定位、符号表、尾随字节共十种拒绝。核错误分类及具体原因，原件仍可读。进程内含清理。
- V-03 · 1400/r03/win64-v3.rs SHA-256 `fea1528f718af731386e80f9e62a5282dd9b1c8c8257e895a80b599e4234ba64`。构建 1.1859535s、执行 1.2621146s。Win64 默认和显式均 WindowsFastcall。实际退出 42/42/43/42，第二和第四次命中无代码发射，原 ID 恢复。ABI、target、runtime、machine 拒绝，伪 PE 及重定位越界后仍能读原件，链接失败后保旧重启 42。probe.log SHA-256 `04de8c7a73151c05f0874342e65fef612bc915fc98455d6914ec4e25c6ee79dd`。

### T-04 · 保留原始结果和合并版增量

原工作树 `lang-1406`、分支 `plan-1406-dev` 与 `plan-1406/auto-lang` 沿用原名，仅指 Windows 1417。r01 绑定 `6b71148cfc`。四组按 §6 制备，Native、AV 使用 fixed-tests.py 原选择器、归档校验、发现与执行，排除具名非 Windows 项，AC 和 43 项用同树 --run-prepared。下一表耗时单位为秒。制备和整次运行由外层计时，发现、执行是运行的子项，未单计的清理已含在整命令内。均 exit 0。原首败 exit 101 仍保留在 T-02。

| r01 组 | 实过 | 原条件与平台排除 | 制备 / 运行 | 发现 / 执行 | results.json SHA-256 |
|---|---:|---|---|---|---|
| ace-native | 544/544 | 跨目标 13，原忽略 2 | 885.714 / 182.111 | 5.104 / 168.626 | `1c844cc365b672b5a0c0540e9ff7e060fddc360b615892864e9267d51fcf7521` |
| ace-av | 2621/2621 | 跨目标 5，原忽略 1 | 371.553 / 686.272 | 2.908 / 679.152 | `8fb97fc94bb8bf489cfd40879abeada16fc573c2a67595758d508fbeccc04658` |
| case-ac-language-parity | 636/636 | 总清单另 2120 NOT_RUN、348 SKIP | 9.477 / 110.973 | 4.771 / 94.328 | `7932d936a3ef2c37dbb522e81cabb3d29012788ab962b5ae3b6e15c11eeac41f` |
| auto-test-cases | 43/43 | 0 | 99.741 / 7.778 | 0.385 / 6.527 | `918b276f316ab6fb0b24578ff16a5d603c17d5d3fb7fd721be9528c416aeb3b8` |

独立核对原始发现、终态、子进程及归档。新增回归 0.350s。AC 含 470 成功和 166 预期诊断。r01 脚本对 fixed-list 的保护误读了 red-list，已逐一核对两份清单，内容相同，SHA-256 均为 `e6759ddbe6718b6419be48e3f53aec153fb934882d6902b4dbf9cb1d085c60c2`。r02 改为核对本轮 fixed-list。没有将旧通过数相加或用于代签。

2026-12-20 · r02。核 `origin/master` 和本地同在 `0f7dfb336cc4b21e955bcafbed334070a95d158a`。只将本案两项重放为 `c8aed8f77f` 和 `7924b8b4709bf0176402393241d6ac9ac2ac3077`。两个 Rust 文件与 r01 完全一致，规范沿用合并后的内容并更新 SD-01 编号。rustfmt 对两文件无差异，0.617s，git diff --check 通过。合并改变发射、目标、前端、AV 与 FFI、锁及 1044/985 身份，四组重新制备。专树和材料为原目录，新轮仅写 r02。编译 2、测试至多 2，原忽略、正式性能、Linux/WSL 条件保留。

`cargo t --list` 和四组 --select-only 分别 0.300 / 0.248s。T-02 同一编译入口 314.687s，--list / --exact 0.144 / 0.403s，1/1，过滤 290。T-03 同源 bss4 构建 0.850s、执行 0.211s。569 B、三个节、原件 SHA、ID 和复验日志 SHA 与 r01 相同。Win64-v3 构建 1.009s、执行 1.414s，四次 PE 为 42/42/43/42，第二、四次命中，错轴、坏件、发布失败后旧件再用成立，日志 SHA-256 `75be1feedd457c6544911838ef824920f1b46d36d303b3b77a3fd3b91847b245`。上述各项均 exit 0。

#### r02 合并版固定组

使用 r01 同入口及同一台 Win64，专树 HEAD 和两个 Rust 文件冻结。保留原始首轮非零状态。AC 的 636 个执行键与原来相同，逐项核 suite、source、case_file 和 oracle，目标外及原条件不计入。43 个键 SHA-256 `ba607d734506086ffb69b8dd288d7dde1f3ccd30b64a3c39fa0a3ee2082bfdb0`，与 1416 原清单同集。各组已核真实终态，nextest 子校验有效，未运行缺口为 0。

| 组 | 首轮通过 / 实跑 | 整命令制备 / 运行（秒） | 发现 / 执行（秒） | 运行退出 | results.json SHA-256 |
|---|---:|---|---|---:|---|
| ace-native | 544/545 | 793.875 / 302.732 | 5.945 / 290.466 | 1 | `3d79750459c281fb137c611417d435797f79e09e304c321e19cddc631d5d1767` |
| ace-av | 2623/2624 | 627.453 / 990.172 | 3.394 / 982.076 | 1 | `e1400b8d4bae29b0f70b4825502ef838eae3984523e577791d9954d6d51479cd` |
| case-ac-language-parity | 636/636 | 10.685 / 140.971 | 4.493 / 127.957 | 0 | `8e7919001890556b14bda2026a8c40ec2ae6b454721b1702dd5e20397ed9b458` |
| auto-test-cases | 43/43 | 15.082 / 10.554 | 0.633 / 8.865 | 0 | `d1cf5da58683cf4e63e6b81f5eba3be2b9cdf2a3c2195e6396ab50b202978224` |

制备均 exit 0，prepared.json 的 SHA-256 依次为 `3f64b2179ff6518c1fd506892e9d1eed68b676da82eddb377198de886d7732ad`、`0413c88cf68a49944ff28e49a28313e747ee1d7712ebd11dfe3d9abb62303bbf`、`4518f1e5c93586755d53054050a6a104cba1aa4fd8f6d31e03a3c6a9611a3b34`、`cc845f95457639dd439a2062b9f71fe98829f23029fd6db41f5033355f3e5672`。Native 原 558 选中减 13 个跨目标、另 2 忽略，AV 2629 减 5、另 1 忽略。保留 Windows PE 孪生、SDK 和混合签名的 Windows 对照。AC 总清单另 2120 NOT_RUN、348 SKIP，目标内 117 SKIP 不重加。Native 新增 COFF 回归 0.342s，audit1027_utf_02 2.483s。补充实测 HELLO、STREAMS、完整退出 1 和 257、正常与陷阱 70 的独立交接见 [1400 §9](../1400-m35-windows-native-abi-acceptance.md)。

两处首败均为子进程截止，外层 campaign exit 1。Native 的 `collections_driver_tier::collections_product_driver_runs_all_original_sources_and_owned_combinations` 在 V07 运行 PE 报 Deadline（23.376s）。AV 的 `stdlib_autodown_runner_1286::stdlib_autodown_1286_run_universal_corpus_shard_1` 在 AC 构建报 rust-lld: Deadline（102.321s）。其余已过键原样保留。

#### T-04 完成 · 原截止、同归档、空闲串行复验

2026-12-20 · stage: work · r1 · outcome: pass · next: review。间隔 3 秒连查两次编译、测试进程和执行租约空闲。保持原算例、输入、时限、制备工具和归档，以 `python -B single17b.py native native-iso1` 及 `python -B single17b.py av av-iso1` 经 execution_lease、verify_prepared、plan_from_manifest、execute_plan，原选择器交集只取对应失败全名，NEXTEST_TEST_THREADS=1。

| 原失败项 | 等待 / 整命令（秒） | 发现 / 执行 / 用例（秒） | 实跑及退出 | 复验 results.json SHA-256 |
|---|---|---|---|---|
| Native V07 所在完整用例 | 561.369 / 19.636 | 4.924 / 13.741 / 8.833 | 1/1，0 | `d371e318a85955e78313a0e4fb22c3da36a506d20da9727c7bec18d58dc62274` |
| AV AutoDown 分片 1 | 1716.287 / 16.283 | 2.897 / 12.375 / 9.515 | 1/1，0 | `f331c0d0b256ebbe5deea1b3d37296d8b59f92578c6799e4affda299787f3a29` |

核对原始发现、终态、子校验和输入哈希，首轮非绿与空闲复验分列。仅按相同全名覆盖两个 Deadline 结果，判为并发环境超时。唯一键并集 Native 545/545、AV 2624/2624，键摘要分别为 `dead9786fea993ebfda811889931260f02090dfa6a29db60eef30be80e76ae48`、`e9e67918b035cda5b38e5a06d26b273b9342df01cdd26d8fa1333788a1fdf3ac`。与 r01 比 Native 增 1 个 Win64 聚合对照、AV 增 3 个 lazy 测试，无移除。AC 636/636，原 43/43。两个归档轮次 Native/AV/43 组的原始警告计数均为 68/176/24，消息与来源文件对照无新增。

T-05 · 2026-12-20 · stage: review · review_scope: final · r1 · outcome: pass · next: merge。独立复审逐项核 `0f7dfb336c` → `7924b8b470` 的生产、测试和 SD-01。AC-01～03 通过。原 569 B 对象和外层块与首次拒绝时相同。原始发现、子校验、三个归档、工具收据与终态逐项复算。重放沿用相同制备工具，并发由 2 降为 1，运行环境摘要因此不同。AC 逐键逐身份与旧版相同，470 成功、166 预期诊断。新增单例 0.342s 低于 10s。既有告警均已对照来源，无新增告警、格式问题、调试输出或缺漏。未发现新增债务。SD-01 文件 SHA-256 `c7b1bef6fb6e318a30fc314a388b028450d8c27dad302a412595f07e03d2d381`。本地另案 1421 的 18 项排除和本案精确同名，AC 目标已绑定 case-parent、mn 与 providers。该案脚本与文档单独复审，按用户指令同批发布，验收记录分列。

T-06 · 2026-12-20 · stage: merge · r1。以远端 master 为基面的干净发布树先 git pull --rebase，再快进至 `plan-1406-dev`。用户随后确认纳入已归档的 [1421](../archive/1421-windows-fixed-case-replay-and-timings.md)。该案从同一基面单独交付脚本及文档，未改产品源码。主线从 `e28b3c9247` 以非快进合并 `620c5563dd461e31d5193913b9b3e35eeba54b6a` 合入 `7924b8b470`。按首父比较恰为本案三个文件，逐个与冻结版本一致。核实两个提交、三个文件及 [SD-01](../../specs/auto-ac/linux-native-platform.md) 与独立复审版一致。合并基面、工作树名与原始材料按 §9 核对，未移动原材料。将 D-1385-01 关闭并把两个空闲重放的终态交回 W2 / W4。若回退，应同时回退检查器、测试、规范和闭环声明，恢复原拒绝边界与未通过标记。归档后按守卫实测补记清理。

#### AC-04 守卫与清理回执

2026-12-20 18:03（Windows 本地）。归档提交 `106606f32c93a4bfeb0e708cdbd96e8427c2a432`。核对命令、实际目录、归属、在用进程与链接。材料仅位于登记的 `D:/autostack/plan-artifacts/plan-1406/auto-lang/r01`、`r02`，未另设 SDK、发行包或外盘验证根。两专树和材料根均经 `pwsh -NoProfile -File D:/autostack/wt-guard.ps1` 分别返回 clean。两个工作树状态干净，复核分支和主线祖先关系后移除 `lang-1406/auto-lang`、同组 detached auto-down、已合入分支与空组。

随树移除根 target 341970 件 / 40538700877 B，full-regression-driver/target 63 件 / 7670175 B。原生集合用例自动写入的忽略路径 docs/plans/attachments/889 共 5802 件 / 372291588 B（含原 V07 失败目录），均在本案专树下，未暂存，随树清理。登记的材料根删除前复核 16199 件 / 1932331094 B，两个轮次全删，无持有。复查各目录均不存在。脚本、样本、命令、摘要与未闭外部范围见本案及各接收计划，未删 1399、1400、1401、1410 或合并核验的独立材料。AC-04 完成。

## 10. 待澄清事项

无。范围外的失败按责任单列。
