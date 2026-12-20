---
plan_id: PLAN-1415
status: archived
feature_name: Windows AAC 语法资料、声明分派与准入回归
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-abi]
current_step: 6
total_steps: 6
---

# PLAN-1415 · Windows AAC 语法资料、声明分派与准入回归

## 0. 变更摘要

用户明确要求修复 [D-1400-04～07](../KNOWN-DEBT-AND-RISKS.md)，原 23 项复验通过后继续 [W2](../1400-m35-windows-native-abi-acceptance.md)。允许低并发并行，超时等空闲后复验。

## 1. 目标

恢复 1046 八种 profile、Gen1 启动、条件目录和已交付的语义准入回归。保留生产语义、既有输入和原负控。

## 2. 架构方案

沿用 017/018 的实际语法与 overlay 选择，生成器和消费者采用同版输入。组合 profile 对共享前缀先识别更具体的声明。复验时分清类型事实、受检 HIR、Bridge 授权和运行结果。

## 3. 技术栈

Windows x64 MSVC、原生 PowerShell、Rust、AAC、固定组与 nextest。材料 D:/autostack/plan-artifacts/plan-1404/auto-lang/r01；实施树 D:/autostack/.wt/lang-1404/auto-lang、plan-1404-dev，真实 auto-down 同组。

## 4. 需求分析与背景调查

依据[仓库总览](../../specs/overview.md)、[AAC 语义](../../specs/auto-ac/aac-complete-semantics.md)、[服务合同](../../specs/auto-ac/aac-service-boundary.md)、[路线](../../design/strategy/v06-m35-delivery-roadmap.md#w2) 和 1400 r03。基面 a7798215a1。首红包括 16 项 Syntax、1 项 Boot、4 项外部声明和 2 项文本。曾经的 Host 与 Gen1 计时重放已有记录，仍须覆盖。1402 及 1414 已落地。

## 5. 详细设计

- 核 crates/core/src/source/cst/frontdoor.rs、grammars/auto-source.at，沿用 file-mode 等现行组合规则。在 public-body 避免 spec-item 的错误恢复遮挡 fn-require-p，保持既有 profile 边界与命名声明。
- 对齐 tests/aac-syntax 的 generate-grammar、CST/编解码验证和 tests/aac-gen1/src/boot_oracle.rs。由真实生成器重新生成 aac/syntax/syntax_grammar_data.at，核编译字节与独立对照，避免自比和写死退出值。
- r2 补充 D-1400-04 的直接解码路径。aac/syntax/syntax_program.at 读取 Rust 现行 u64 修订号时保留全部小端字节，按 V-02 由 tests/aac-syntax/native_driver.at 核高位非零、截断及未知 codec 拒绝。保持 wire、原预算和平台范围。
- 核 tests/aac-syntax/src/native.rs 及 semantic_foreign.rs 的真实调用阶段。分别验证合法 provider 的事实和受检 HIR，错参、句柄、回调、布局和权限反例必须真实到达，禁止以宽泛成功替代。
- 核 aac1050_bridge.rs 与 aac1050_mir.rs。显式授予文本能力并验证未授予时被拒；新文本与借用文本分别核实运行 42 和当前诊断。不得绕过准入。
- 规范增量为空。恢复原合同，不更改公开 ABI、特性、门槛和平台条件。

## 6. 测试设计

V-01 按 r03 原始 nextest 终态和语义明细还原 23 个精确名称并对账。V-02 独立编译各 profile、生成两次比字节，核 file-mode、pub spec fn 与命名 spec、条件 guard、目录顺序、缺件和环路、Boot。V-03 全部外部声明与 MIR/Bridge 的合法、错能力、错类型和生命周期对照。V-04 在本树先 cargo t --list 与 --select-only，预制 runtime-dev、1046、1047、CT、Gen1 及 provider，按固定组 --prepare-only --debug-tools、--run-prepared 运行 ace-aac-syntax、ace-aac-host、ace-aac-bridge、ace-aac-gen1、ace-aac-frontend，单列 case-aac-gen1-language-parity、原 193 项与 CT/hosted。共享语法按实际 profile 核 ace-syntax/ace-source 及关联消费者，记录具体范围。Windows 排除 Linux/WSL、正式性能。核真实子项、阶段、首败、耗时。原超时项空闲复验。V-05 交 W2 后核增量并继续 Windows 验收。

## 7. 验收标准

AC-01 work · V-01、02 生产与生成语法一致，原目录及启动对照恢复。AC-02 work · V-03 原语义用例保持准入和反控。AC-03 work · V-01～04 精确 23/23、相关组验收且无遗漏。AC-04 review · 独立复核原件、代码、规范影响、警告与新增用例 ≤10s。AC-05 merge · V-04～05 冻结门、合入归档、台账、守卫及在途交接。

## 8. 执行步骤

- [x] T-01 work · 还原首败与生产合同，V-01，AC-01。
- [x] T-02 work · 接 T-01，修复语法资料与分派，V-02，AC-01。
- [x] T-03 work · 接 T-01，校准声明及文本核验，V-03，AC-02。
- [x] T-04 work · 接 T-02、03，逐名及组验证，V-01～04，AC-03。
- [x] T-05 review · 接 T-04，冻结独立复审，AC-04。
- [x] T-06 merge · 接 T-05，合入、交 W2 验收与守卫清理，AC-05。

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1415 r1 · outcome: pass · next: work。用户直接授权上述四项修复及验收，依据 a7798215a1 的 1400 §9 和 D-1400-04～07。未授权扩展合同。

T-01 · 授权基面 `a7798215a1d4a028062120380225a42408f91d5b`，专树基面 `350d496cc1d42444095592e72ffe6c969686f44c`，依赖 auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。1400/r03 的四组 results.json 和 sem-run.err 与原计划 SHA-256 一致。读取 19 个首败去除已有独立通过的 Host 与 Gen1 扫描，补 6 项语义原始失败，按完整 nextest 二进制名、$、用例名排序加 LF，23 个唯一键 SHA-256 `1a5c167c12be4b7f410a87a08312d3dfe208d46a0dc90a4e37914d2ee5ece649`，0.0045128s。明细为 16 项 conformance、1 项 gen1、4 项 semantic_foreign、1 项 aac1050_bridge 和 1 项 aac1050_mir。原输入及断言见 1400 §9。

12:45 核全机无并发测试或构建，等待 0s。Windows x64 MSVC。按用户裁定 CARGO_BUILD_JOBS、NEXTEST_TEST_THREADS 各 2，显式长原子和精确复验串行。关闭本进程 sccache，CARGO_INCREMENTAL=1，dev/test，运行库 runtime-dev。TEMP、TMP、AUTO_PLAN_ARTIFACTS 使用同一材料区反斜杠绝对路径。cargo t --list、八组 --select-only 3.1796052s / 0.22732s。运行库构建 4.6831237s。全部使用 --locked --offline。

2026-12-20 · stage: new · PLAN-1415 r2 · outcome: pass · next: work。初次恢复实际 overlay 资料后，以 1046 的 parse 入口核对。auto 的两项文件模式、aac 的模式、声明及组合共 9 次都报 DECODE_ERR 1。原 dec_head 拒绝修订号的非零高字，而 Rust 生产方使用完整 u64 复合摘要。r2 在原 D-1400-04 修复范围补充解码与防截断控制，不修改协议或原验收标准。首轮 1046 与同输入的 1047、Gen1 预制保留，不用于 r2 的通过证据。

T-02 · `cargo build --locked --offline -p ace-aac-syntax-conformance --bin generate-grammar` 70.5928684s。两次 stdout 分别 0.3407364s、0.2926973s，SHA-256 相同 `f691d23c378f732684870594d44c086120d5f64d08b9c6b1930157ff79d0aa6b`，纯 LF。生成资料只改变 auto（29800→29852 字节）和 aac（57184→57236 字节），按生产 overlay 单独编译八种程序逐字节匹配，0.0048922s。另在同版语法库上用 declared_profiles 枚举前后各 28 种 profile，按生产选择 auto/auto-packages/aac 的 auto-file-mode 和 config-document 的 auto-config。显式 rustc 生成对照入口 0.178456s，执行 2.1782223s，唯一字节变化为 aac，其他 27 种程序不变。外置对照使用基面 Git 原字节，早期 auto 的差异属于嵌入资料未跟随生产变动。

T-02 续 · 分派只调整混合 aac 的公共声明，先试无恢复的 spec fn，再由命名 spec 处理恢复。生成器与核验分别装入 file-mode，Auto 对照和 Boot 直接取生产 SourceProfile::Auto。解码器保留完整 8 字节，header 的修订槽指向常量池。native_driver.at 与同目录其他驱动统一 LF，重建含该文件字节的 1046。1047 与 Gen1 已在 r2 重建，1055 只取自己的 ct_modules 及 CT 驱动。构建 1046/1047 工具三轮 31.3041921/2.4393348/1.9794009s，1046 预制 13.8710556/17.8834274/16.0012034s，1047 70.2931012/82.9738082s，CT 3.3581282s。Gen1 工具及预制首轮 77.4931392/172.3187352s、末轮 2.2414304/184.9019983s。provider、native 预热构建/运行、hosted 构建/夹具、语义外部声明夹具各 29.5725424、24.791274/1.9248431、1.7315778/0.4788932、0.7617646s，均 exit 0。

T-03 · 外部声明同一授权页先核 type-report 每个 import 的 PENDING 4 数量，再核 verify HIR 的 main 实体与签名偏移。偏移从独立 provider 描述的结果、元数、参数数推导，保留错参、凭据、回调、布局和权限反例。文本 ABC 先证未授权 bridge.capability 与空载荷，再只授 TEXT_RUNTIME_CAPABILITY 并由 AV 得到 3。新字面量列表仍得 42，借用变量固定同一源、调用区间、source.type-mismatch 及无 ABC。

T-04 逐名 · 对应实施提交 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955`。使用 cargo nextest list/run --locked --offline -p ace-aac-syntax-conformance -p ace-aac-gen1-conformance --features ace-aac-syntax-conformance/aac-foreign-semantics --config-file .config/nextest-full.toml，限 conformance、gen1、semantic_foreign、aac1050_mir、aac1050_bridge，按原键精确 -E test(=...)，逐一比对 libtest-json-plus 终态。首次编译及发现 319.8268473s，运行 37.2704191s（内部 24.553s），新增 2.3835496s。整理格式并重建原生驱动后发现 7.6057101s，运行 26.1272957s（24.992s），原 16 + 1 + 4 + 2 共 23/23，158 未选，最慢 3.898s。新增 file-mode 节点、两类 spec 分派、高位非零/截断/未知版本 3/3，178 未选，2.4439719s（1.270s），最慢 0.692s。均 exit 0。两份终态 SHA-256 分别 `a17bdd560fbdd352c87f8de691577c8c9961c16adcc0e081fd9f22dadd745277`、`ce2ef44ee6b7eb58abea52c972e34b31e02d71a26adbff42917e37b09b04ed81`。两包 cargo check --all-targets 增开 aac-ct-bootstrap 及 portable-frontend，59.8127305s，exit 0。git diff --check 及 8 个 Rust 文件相对基面 rustfmt 分块比较均无新增问题。十组 --select-only 0.3175975s。

T-04 · PE 与消费者。按 DOS 入口偏移逐件核 PE 签名、8664 和 020b，0.076353s。Gen1 编译、执行、Bridge、worker 以及 1046、1047、1055 与 collections 副本均通过。1046、1047、1055、Gen1 的 driver.manifest SHA-256 分别为 `3ed61a9b948a1db748b2c7b9dfad598ecd0aa8473942da0f464d9cae9a19ea33`、`e031b484e70090e85818cc8895cccea12ff26a242b32e2d39f0dbabbc44b044b`、`e37fc506f656a04e721f3f66cb613edd217f6eccac11616739fc17fae9cb40dd`、`b651cd7ecad54dde06dd5c85b221b0c41edc6dc040e41e89dbfe7937d5986cff`。CT 指纹仍为 095e68bfea319515。首轮用 target/debug 的当前文件与副本比对，发现 nextest 已重建同名 gen1-worker。按真实消费读取 gen1b/tools.manifest，使用同树 blake3 rlib 编译并逐件核 2 份预制工具，0.1657339/0.0736543s，均匹配原绑定（Bridge 8b91c66046b79bb8，worker af1b566a2ad94375）。

Gen1 与 mn-worker case-run 重放 1400 r03 的 c_strlen("hello")，源码 SHA-256 `6b06129ec37572b9bc027cba63ce2fd42502069ae840d959627a8bb90d7d56cc`。初次自制请求漏 artifact_root，0.2419595s 在 gen1.request 被拒，未进装载。补入真实隔离根后，保留 PATH 同名库、描述符与 .lib，仅改 DLL。缺件 / 错摘要 / 恢复分别为 foreign.prepared / foreign.artifact / 程序返回 5，Gen1 错件外层 gen1.foreign，恢复有真实链接和可执行摘要，MN 恢复恰链接及运行各 1 次。6/6。Gen1 单项 0.026395/0.027716/0.538446s，MN 0.126331/0.006538/1.628073s，整命令 0.7077835/1.8895556s。两组 response.json 按相对路径排序拼原字节 SHA-256 `8693eef6fde793334aa121b8779424e0bf61d6b61169e852ce5fe3f7f2a544a2`、`0069c4f61a4292f18597d85bcc3678cbaed5b4de65d6f7794ae2ccb817165560`。

V-04 · 冻结 `bcaa0f2661`，cargo t 表内九组（依次空格分隔）--prepare-only --debug-tools --out "$P/pre"，--run-prepared "$P/pre/prepared.json" --out "$P/run"。准备 1303.8484161s，整条运行 219.0684892s，驱动 217.9902s，均 exit 0。编译最多 2 路，测试实测串行。按原件核对 source_state、逐项 libtest-json-plus、selected、not_run、错误表和 child_validation，0.024045s。发现和启动含解包，运行含子进程清理，未另拆。

| 组 | 通过 / 原忽略 | 发现 / 运行 s |
|---|---:|---:|
| ace-syntax | 180 / 0 | 0.90045 / 10.40822 |
| ace-source | 1449 / 1 | 0.47347 / 81.91535 |
| ace-aac | 28 / 0 | 0.56185 / 25.59367 |
| ace-aac-frontend | 4 / 0 | 0.37448 / 14.29021 |
| ace-aac-incremental | 22 / 0 | 1.20889 / 8.43202 |
| ace-aac-syntax | 56 / 0 | 0.48609 / 32.54139 |
| ace-aac-host | 22 / 0 | 0.81416 / 18.32965 |
| ace-aac-bridge | 12 / 0 | 0.34405 / 1.42820 |
| ace-aac-gen1 | 33 / 1 | 1.07574 / 18.37015 |

1806 个唯一终态全部通过，另 2 个原忽略为 run_exe_60s_deadline_bounds_descendant_pipe_hold、compiler_image_must_emit_and_run_the_independent_probe。可移植 54/54。原生四组实跑 123/123，与 1400 r03 的 120 个键求差，仅新增三个控制。目录原例 0.261728s，Boot 0.235406s，Host 2.193029s，Gen1 corpus 9.576084s（仍用 10s 门）。并集键排序后加 LF 的 SHA-256 `3723f219a5a97b14ee280c9b9e987cdb46f2bd63514527f238cfa168b33345c2`，prepared.json 为 `b66e93672709930d2d2b5bd6b821371b36fbdee74480f229216b5798e1afe20e`，results.json 为 `dbb89eb27352ee24030acbd9ec0d213cb4acad1ce5264a514de15ae141346d4a`。

V-04 续 · cargo t case-aac-gen1-language-parity --prepare-only、--run-prepared case-prep/prepared.json，5.4001741s / 28.2546236s，exit 0。发现 4.363166s、运行 18.651576s。按 probe/run 及 ac-aac-gen1/native-run-v1 选 29 项（28 gen1、1 ac-native），实过 29/29，逐键与源和 oracle 对照 0.035936s。另 2727 NOT_RUN、348 SKIP。键按序逐行 LF SHA-256 `1d73ec65cc732fdbf6a589a015157d0a5f9cf35b8e8ec13d79e16f64341a98d9`，prepared.json 为 `2c6a79896239a1dd8c35eddc50a4fd5aa80c71a1bb3636993ee30fa89de8a473`，results.json 为 `9875a204c5eb120d97fe87dcf5d2e10547ef03e9b850b6b9f278c370dc1f4414`。

cargo test --locked --offline 原生补充，--no-run / --list / --test-threads=1 --nocapture 均 exit 0。ace-aac-syntax-conformance --features aac-ct-bootstrap --test semantic_conformance 的 aac1048_ct_constant_change_、aac1048_ct_executes_instanced_、aac1055_ct_ 共 4/4（过滤 83），4.7954172/0.64357/4.2296871s。ace-aac-bridge --test hosted 的 gen0_native_auto_client_ 2/2（过滤 16），2.8624987/1.0344513/3.3948791s。包括资源失败恢复、未授权拒绝及交换释放。

V-03、04 · 同一提交使用 cargo nextest list/run --locked --offline -p ace-aac-syntax-conformance --features aac-foreign-semantics --config-file .config/nextest-full.toml，指定下列四个 --test，运行 --test-threads=1 --no-fail-fast --success-output immediate。发现含编译 2.9856726s、运行 176.7325225s，内部 175.624s，均 exit 0。semantic_conformance 83/83、semantic_foreign 5/5、aac1050_mir 103/103、aac1050_bridge 2/2，原 **193/193**，0 skipped。对账 0.00457s，与 r03 逐键一致，无内层跳过。sem-run.err SHA-256 `f7b5b338ecf2d598183a82bfbb6b767ed08d9e922884a28c7275535b48d1d6e1`。23 个定向复验与完整组有交集，禁止相加报总数。

**stage: work · r2 · outcome: pass · next: review**。AC-01～03 完成。交独立复核 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955`、专树及本轮原件。补注跨线异常。W2 的 Win64 原生适用集 543/543、语言消费者 636/636 通过。顺查 W1 摘要真实职责组 auto-test-cases 为 37/43，aac_baseline 的旧身份在 1415 前已有五项失配，当前 grammar 摘要又有变动。原始失败保留在 1400 r04 下，归 1399 与 1044 维护方另核。本案未变动该合同及其断言，不以 1415 代签 W1 或里程碑。

**2026-12-20 · T-05 · stage: review · review_scope: final · outcome: pass · next: merge**。独立只读复审由 dll_audit 完成，核对 r2 实施 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955`、全部 12 文件、历史首败与原始发现、子项及逐名终态。AC-01～04 通过，详见[复审报告](../../reviews/plan-1415.md)。冻结组新增三项最慢 0.696s。check 的 65 条警告与 1400 r03 同源位置逐项一致。1046/1047 A2R 生成 Rust 的警告为 7830/19338，原 7826/19337。各新增两块资料，每块生成一处 unused_mut 和一处 unused_parens，1047 另少三处生成名告警。PeekNamedPipe 声明告警为存量。手写代码未新增告警，未放宽断言或跳过。SD 三字段均为空。auto-test-cases 失败另见 D-1399-01，已在 6be234d5c0 的 43 项逐键复现。

**T-06 · stage: merge · landed / canonical_verified**。2026-12-20 13:41:59，本地 master 由 `350d496cc1` 以 git merge --ff-only 快进到 reviewed_commit `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955`，Git tree `696b498a98f6243047745bc182e89807f46ef148`。提交、树和构建输入未再变化，复用上述冻结并集。AAC 语义及服务合同 Git blob 仍为 8071485f6d1ccdd75e156f39b9393b63431c2b42 和 daedb10764d896b5852ae986f251fa841a2ca0b5。无新增公开规范或索引写入。D-1400-04～07 在[台账](../KNOWN-DEBT-AND-RISKS.md)关闭，V-05 已交 1400 和 1401 的 delta06。范围、回退与跨线保留见[交付报告](../../reports/plan-1415.md)。本案不替代里程碑批次。

材料核对。普通构建只在 lang-1404 的 target 和 scripts/full-regression-driver/target。外置范围仅 plan-1404/auto-lang/r01，含临时根、生成资料及独立对照、三版 1046、两版 1047 和 Gen1、CT、providers、DLL 变异、测试归档、语言消费和运行记录。没有外置安装或其他盘符副本。只读引用 1400/r03 的原件，1400/r04、1399/r02、1401/r01 为各自独立在途证据。两棵树干净，无相关活动进程。wt-guard.ps1 对两树和材料均 clean，无保留项。

**2026-12-20 13:45:02 · stage: merge · outcome: pass · archived**。归档提交 `94c0bd0693ba5aec0419497e547e5285a4ed5671`。两树移除前分别复跑 D:/autostack/wt-guard.ps1 均 clean，git worktree remove 各 exit 0，git branch -d plan-1404-dev 成功，复核组目录为空后移除。随树清理两个 target 共 62,598 文件、34,852,440,648 逻辑字节。核对登记和真实路径，无活动进程、外部根或遗留依赖。再验 plan-artifacts/plan-1404 全部文件位于 auto-lang/r01，守卫 clean，移除 133,037 文件、1,030,839,905 逻辑字节。组和材料均已不存在。关闭本案登记，无具名保留。1400、1399、1401 均继续在途。

## 10. 待澄清事项

无。超出上述范围的问题按 W2 归属登记。
