---
plan_id: PLAN-1406
status: archived               # drafting → executing → execution_done → reviewed → archived
feature_name: m35-spark-aac-native
author: [Codex]
plan_revision: 3
created_at: 2026-12-20
updated_at: 2026-12-20

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: [docs/specs/auto-ac/aac-service-boundary.md, docs/specs/auto-ac/aac-hosted-profile.md, docs/specs/ace-migration/m2-stdlib-io.md]
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-ac/aac-service-boundary, auto-ac/aac-hosted-profile, ace-migration/m2-stdlib-io]
current_step: 7
total_steps: 7
---

# [PLAN-1406] m35-spark-aac-native

## 0. 变更摘要

2026-12-20，OS-103 归档后用户从 01a28efe-4551-7da0-bc44-5699278cad28 分派本独立会话只实施 D4，授权立项至条件式本地归档。限 auto-lang，不推送，不动并行案。本案主办 Spark Linux ARM64。

## 1. 目标

让真实 Auto 编译入口读取最小输入，经 ABC 服务得到可运行 ARM64 ELF。独立核 Host、Bridge 和 CT 失效恢复。保留 Windows 及既有认证分母，不承诺 M7 全量自举。

## 2. 架构方案

复用 Gen0 制备的 1053 compile 入口（Auto 语义驱动经 A2R 生成），worker 管身份、预算和生命周期，服务重验 Typed MIR 后按域发射或执行。只接已验证的本机标量路径，错误闭合，不隐式换后端。分清宿主工具 ELF、服务产生的可重定位对象和被执行的成品。

## 3. 技术栈

Rust dev/test、Auto、AV CT、Cranelift AAPCS64、LLD、静态 ELF，cargo t 固定组。所有制备显式分离，在专树内操作。材料 P=~/autostack/plan-artifacts/plan-1406/auto-lang，普通 target 专树独占。

## 4. 需求分析与背景调查

- [总览](../../specs/overview.md) 的多后端职责按实际根 workspace 定位。[D4](../../design/strategy/v06-m35-delivery-roadmap.md#d4)、[M3.5～M7](../../design/strategy/aac-delivery-roadmap.md#hosts)、[59 Spark First](../../design/59-aac-native-bootstrap-and-compiler-subject.md#spark-first-aac)、[83](../../design/83-spark-native-linux-and-arm64.md#spark-first) 共同限定范围。
- [1395 §9](1395-m35-aac-portable-development.md) 和[报告](../../reports/plan-1395.md)仅证 Host 8、Bridge 1，真实请求在 execution::run 被 bridge.domains 拒绝，host_files 受 cfg 限制。D-1395-01 仍 OPEN，gen1-worker::run_chain 非 Windows 的返回分支使 None 无类型。1053 制备带 MSVC /STACK，消费端仅 PE。
- [1391 §9](1391-m35-ac-aarch64-startup-and-elf.md) 主线 e61ba29f2 的显式目标、启动、静态链接与封存执行可先用。1404 fd01cdd69 只读，采用前复核主线与 §9。1398/1403 只证 AV 等已交付形状，1405 独立在途，禁止把准备能力推作 Gen1 动态装载授权。

## 5. 详细设计

T-01 先在原基面证首红。T-02 核真实文件读取、非 ASCII 和 NUL。T-03 沿 AQ01/AR01 和 Client 核目标域、请求身份、ABC 检验和响应摘要，独立 ARM 分支限定模式，拒错 ABI、未授权外部和超范围服务。T-04 显式制备编译器、worker 与桥，核源与工具身份，编译源→ABC→桥→静态链接→核架构、装载及依赖→运行；调用方拥有临时文件和子进程，所有终态回收。原 MSVC/COFF/PE 校验不降级。T-05 核 S3d 主线采用与涉及 FFI 的实际边界，登记双端差额；路线仅在实际状态变化时更新。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/aac-service-boundary.md | Windows → 另列 Spark 标量对象、CT 和 Gen1 入口及拒绝 | 界定可用服务 | AC-01,03,04 |
| SD-02 | modify | docs/specs/auto-ac/aac-hosted-profile.md | 追加实测 ARM64 文件服务与未迁项 | 标明真实后端 | AC-02 |
| SD-03 | modify | docs/specs/ace-migration/m2-stdlib-io.md | Linux 环境项和 argv 误截前 64 字节 → 按完整边界读取和转发 | 真实 Host/编译器使用长路径 | AC-02,04 |

## 6. 测试设计

以下均为拟验，work 定向、review 独立核断言、merge 冻结并集。新用例含清理 ≤10s；冷构建和真实编译链接在独立准备/集成阶段计时。错峰前核全机进程。
- V1 cargo t ace-aac-gen1 --discover-only 前后对照 E0282，实跑非零，拒绝 provider 与空提供方正控。
- V2 ace-aac-host 的 Auto host_files 读 Unicode 路径与内嵌 NUL，核字节/错误和恢复。
- V3 ace-aac-bridge 的真实 Client/worker 以 fixture(false) 等编码闭包，验对象机器、CT i32 7，错域、坏 ABC、限额、取消后新请求仍为 7，失败空载荷、无遗留。
- V4 prepare-gen1 编译入口及 gen1-worker 请求最小 main，校验真实 ABC、ELF 与退出值、变值、错误源、错件、服务拒绝后重放。核独立观察和资源清理，不用 Hello/参考替代。
- V5 cargo t --list、组 --select-only、--prepare-only / --run-prepared，含上述三组及实改职责与下游；原平台条件保留，零发现另列。指南 §9 交 W1/W2、OS-102。

- V4b r3 对同一长路径重放，检查 Linux 完整环境项、argv、Auto 原生客户端经真实服务返回 7、清理文件和分配。增加 ace-spark-stdlib、ace-spark-platform-io、ace-spark-a2r、ace-stdlib 等适用下游核验，不改变 Windows 分支。

## 7. 验收标准

- AC-01 work V1 构建根因修复并核提供方边界。
- AC-02 work V2 真实文件服务和失败恢复。
- AC-03 work V3 ARM 对象、CT、拒绝与恢复。
- AC-04 work V4 真编译器、产物执行和负控。
- AC-05 work/review 依赖采用、适用组和 V5 交接，独立逐项审计、健康与债务。
- AC-06 merge 冻结验证、规范对账、归档及安全清理。

## 8. 执行步骤

专树 /home/zpm/.codex/worktrees/lang-1406/auto-lang，plan-1406-dev，同组 auto-down detached。

- [✅] T-01 work tests/aac-gen1/src/bin/gen1-worker.rs 复现并修复 V1 / AC-01。
- [✅] T-02 work tests/aac-host/src/lib.rs、tests/host_files.rs 接 V2 / AC-02。
- [✅] T-03 work crates/aac-bridge/src/{protocol,execution}.rs、tests/conformance.rs 及 crates/native/src/{emit,linux_lang}.rs 复用 1391 标量发射，实施 V3 / AC-03。
- [✅] T-04 work T-01/03 后 tests/aac-gen1/src/lib.rs 与 worker 接 V4 / AC-04。含 aac/support/paged_file.at、aac/host/bridge/client.at、crates/aac-bridge/tests/spark_hosted.rs 与 stdlib/ace/sys/sysplat_lnx.at 的实跑阻断修复。
- [✅] T-05 work 复核主线依赖、V5 和 §9 交接 / AC-05。
- [✅] T-06 review 冻结复审 V1～5、差额和 SD / AC-01～05。
- [✅] T-07 merge V5 冻结并集及采用、落规范、归档、守卫、登记核销 / AC-06。

## 9. 复审记录

2026-12-20 stage: new · PLAN-1406 r1 · outcome: pass · next: work。用户分派见 §0，基面 0048e0a3f 与 §4 各节。核现有会话、计划、worktree 无重复，远端 master 00bea2bbb 下号 1403，v0.6-dev 下号 746，本地 1406，由 scripts/new-plan.sh 原子取号 faebc4576。master 保留分叉。未执行产品测试。

### stage: work · 执行中 r2 · 2026-12-20

- 已关联 §8 树 167fea07f，auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。登记 P、TMPDIR=P/tmp、AUTO_PLAN_ARTIFACTS=P。全机先核 cargo/nextest、rustc、linker 等，避让 NOTES-009 3903943、3932324 和 1404 多轮门，间隙独立实施，非连续等待不计测试时间。cargo t --list 0.319s，三组 --select-only 0.082s。
- V1 原 cargo t ace-aac-gen1 --discover-only --out P/red 64.144s 首败（父 1、子 101，617/647 E0282），524790f23 将 Windows artifact 消费和生产同域，重放 8.043s 发现 34，执行 0。提供方负控随 V4 实跑。
- T-02 V2 a6b745a16。cargo test --locked -p ace-aac-host-conformance --test host_files -- --test-threads=3 首轮 22.752s（编 19.96、执行 2.75）5/6。Linux 缺工具时子进程 EXECVE 返回后 EXIT_GROUP 127（crates/av-core/src/platform_io.rs），修正 Linux 独立预期，Windows cmd.exe 与 -1 保留。重放 5.032s（执行 2.63）6/6。真实文件、拒绝、原子发布保旧重试、子进程 7/-11/127。
- V3 新的 ARM 请求在旧门 cargo test --locked -p ace-aac-bridge --test conformance -- --test-threads=2 首轮 3.257s，0/7，bridge.domains。接域后 5.460s，6/7，单导出判据不适合 _start 多导出支持件。r2 明列 native 共享发射路径，保持 1391 原入口 host-console 限制，独立核单符号和多符号对象。原基面 ARM runtime-dev 0.735s 首败 E0425 os_reserve 等，待 1404 实际采用重建。1398 04a7dff7b、1403 cbe8d459c、1405 e41242277 只交各自 AV、GNU 与回调范围，直接 AC 无动态 provider 准入。
- 本案新增实链集成只在独立入口跑。Gen1 组 34 中 15 个 gen1.rs 用例分别核 Windows 依赖、可复用编译入口和显式集成，不拿无准备的 Windows 产物伪装通过。

### stage: work · r3 真实依赖修正

V3 3.071s 7/7，执行 0.40s。主线 1404 实施 103b91dc1、落地 f3dcedbb8、归档 57a9f3563 §9，承接 1405 e41242277。专树 guarded rebase 4/4 同义。锁 940cb44c20a24f98b12b87740ff816140cd76f5d8412f83e4f9ada378ab88d05。ARM 三库 1.342s、工具 14.121s、compile-only c1 79.309s。Auto 目标导入改用 #in，实跑 first 对 2+3*4 在 2.370s 报 gen1.compile，进程成功却无报告。strace -e trace=%file 0.187s 见 AAC1047_INPUT 在第 64 字节截断，OUTPUT 误写 P/../auto（14 B ERROR os.read，SHA256 4b22d0881a04f610d5ccae39ca760760d7377159bdb00dfdb234113556515555，核归属移 P/truncated.report）。Auto 原生 Host 首败命令 16.413s 含准备，执行 1.47s exit 80，allocs=frees=1915。跟踪先误选 .d 未执行，改用可执行件 1.92s 见 execve 路径截到 ace-。两个实证同源于 Linux 平台 t64 单层固定遍历。r3 在原 D4 范围修复必要调用路径并增加 SD-03，旧失败保留，原运行时、MSVC 和预算不变。

### stage: work · r3 · 主线实链和恢复

Linux aarch64 Spark，rustc 1.100.1 20ddd0171，LLD 23.1.5 d15019606d781d75，专树与 §8 一致。实施 eacf980d15d818663665f08be08d1fab7db64624，基面 f3dcedbb8。复用 1404 §9 核定的源码入口与命令，在本树新建所有产物。CARGO_BUILD_JOBS=6。部分检查前后可见 NOTES-009 或 1404 后续进程，先检查全机错峰，未停止他案进程。不同阶段并发时间不累加。

**复建命令**　取本案全新绝对材料目录 P，专树根执行。c3 是首次实测后的独立制备版。P/inc 仅本树相同工具链增量缓存。制备时主线程栈 32768 KiB，没有提高用例墙钟或语言资源上限。

```bash
export AUTO_PLAN_ARTIFACTS="$P" TMPDIR="$P/tmp" CARGO_BUILD_JOBS=6
mkdir -p "$TMPDIR" "$P/c3-tools"
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
export ACE_AAC_COLLECTIONS_LIB="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev/libace_collections_runtime.a"
export ACE_PREPARE_GEN1_COMPILE_ONLY=1 ACE_PREPARE_GEN1_RUSTC_INCR="$P/inc"
cargo build --locked --profile runtime-dev --target aarch64-unknown-linux-gnu -p ace-collections-runtime -p ace-text-runtime -p ace-sched-runtime
cargo build --locked -p ace-aac-bridge -p ace-aac-gen1-conformance --bin gen1-worker --bin prepare-gen1 --bin ace-aac-bridge
for f in ace-aac-bridge gen1-worker; do objcopy --strip-debug "target/debug/$f" "$P/c3-tools/$f"; done
export ACE_AAC1053_BRIDGE="$P/c3-tools/ace-aac-bridge" ACE_AAC1053_WORKER="$P/c3-tools/gen1-worker"
(ulimit -s 32768 && target/debug/prepare-gen1 "$P/c3")
export AAC1053_GEN1_DIR="$P/c3"
cargo test --locked -p ace-aac-bridge --test spark_hosted -- --test-threads=1
cargo test --locked -p ace-aac-gen1-conformance --features spark-integration --test spark_gen1 -- --test-threads=1
cargo test --locked -p ace-aac-gen1-conformance --test gen1 -- --ignored --exact gen1_worker_request_admission_refuses_wrong_invocations
```

- 旧基面只编工具 36.435s。c2 工具 10.767s、制备 79.352s。修正 Linux argv 每参数与环境扫描，防丢字节和残缺记录误匹配，实际长路径同源重放 2.503s 返回 14，ABC 110ecfaf0ca54cd4。host/bridge 16.630s 含编译 10.24s，27/27。genfirst 8.705s 编 7.12s，当时 34 项中 21 执行，20 绿、1 红、另 13 原 ignore/平台及显式集成不计通过。真实 ELF 被旧测试当 PE，报 not an MZ executable。保留 MSVC 时间戳变体和独立 PE 正负样本，在 Linux 同时断言当前 ELF 被 PE 归一化拒绝。
- 专项首编 6.329s。c2 未去调试区的 Bridge 116 MiB、worker 94 MiB，重复校验大文件，恢复测试 10.571098s 超门、提供方 5.059100s。c3 保 dev、溢出检查与调试断言，只在制备阶段对两个工具副本 objcopy --strip-debug，分别 0.187、0.041s。未减输入、请求数或摘要检查。c3 工具 4.796s、制备 77.788s，另一次 dev 复建 0.161s 和相同 objcopy 后 cmp 两件逐字相同。首次试比 target/debug 出现差异，查明 cargo test 复用此路径放测试配置工具，使用独立预制目录的校验有效。readelf -hW -lW -dW 三宿主均 ARM64 ELF，解释器 /lib/ld-linux-aarch64.so.1，依赖 libgcc_s.so.1、libc.so.6，Bridge 和 worker 另有 libm.so.6、ld-linux-aarch64.so.1。编译器、Bridge、worker SHA256 前缀分别 0a1c485811673a78、ca47b6559829b1db、6586c19f4e8310f1。编译器源、可执行件 BLAKE3 97fcdaaaa0615fcd、30198356f2618be2。
- c3 联合 --no-run 6.953s，逐例跑实际 test 档二进制 --include-ignored --exact，以下单进程外墙钟包含子进程和清理。试验重放 cargo test --locked -p ace-aac-host-conformance -p ace-aac-bridge --test host_files --test spark_hosted --test conformance --lib --no-fail-fast -- --test-threads=2 共 28/28 6.519s，Gen1 --test gen1 --lib --test certification --bin gen-next 22/22 8.067s，13 项条件另列。真实 worker 请求准入用例单独实链重放，余 11 个 PE/生命周期/外部案和 1 个 gen-next 原 ignore 的完整代际预制案未执行。未把认证夹具通过计为 1143 认证。
- Native 同 1404 §6，M35_RUNTIME_DIR、M35_X86_RUNTIME_DIR 指本树 runtime-dev 目录，M35_ABI_DIR=P，ACE_LINUX_TEXT_OBJECT=ARM Text 库。x86 三库 1.167s，as 两次 0.0043/0.0041s，cargo test --locked -p ace-native --lib --test spark_object_1390 --test spark_elf_1391 --test spark_runtime_1404 制备 16.782s，--list 0.170s。lib 跳 Windows audit1027_utf_02，原 ignore 2，54+5 通过，命令 1.407s；显式 1385 v04 实链 1 通过 0.372s。1391 和 1404 --include-ignored --test-threads=1，10+12 全过 6.397s，含内部子进程。84 项中 82 执行。另一未跑项是需要旧仓材料的 1385 v01 原 ignore。Windows ace-native 和 x64 ace-linux 按对应主机签收。

| 实际专项用例 | 秒 | 观察 |
|---|---:|---|
| auto_elf_exchanges_ct_and_releases_files / auto_elf_executes_ct_initializer | 1.380615 / 1.457479 | Auto AC 客户端实链 ELF，非 ASCII 路径，标量与带初始化器均返回 7，交换文件消失、分配释放相等非零、六计数清零 |
| compiler_output_changes_and_survives_refusal | 5.141929 | 2+3*4 → 14、未绑定名拒绝、257、重复 14，源和工具重算摘要、不同 ABC/对象/ELF、恢复 ABC 同一 |
| provider_refusals_do_not_poison_a_plain_request | 2.417907 | C/Python 分别 gen1.foreign / gen1.scope.foreign-python，普通 70 有效 |
| gen1_worker_request_admission_refuses_wrong_invocations / spark_refuses_foreign_machine_even_with_matching_digest | 1.285006 / 0.145439 | 错请求、真实 7，改 EM62 重签、旧源拒绝再恢复 |
| cert_valid_chain_with_metadata_only_differences_yields_unsigned_candidate | 0.061141 | 认证夹具和真实 ELF 拒绝 |
| linux_long_environment_records_and_argv / linux_process_exit_timeout_and_missing | 0.931481 / 1.843249 | 长键值、跨 64 字节 UTF-8 与带空格参数，7/-11/127 |
| t03_dir_locate / t03_env_target / v01_module_read / v01_nul_path_refused / v02_publish_preserves_old | 0.872091 / 0.925853 / 0.921826 / 0.929871 / 0.921108 | 路径、环境、NUL、发布回退 |
| spark_ct_cancels_a_running_worker_and_reaps_it / spark_ct_exhausts_fuel_then_recovers / spark_scalar_objects_and_refusals | 0.106274 / 0.204498 / 0.201068 | 观察请求线程真实子进程后取消并回收，指令耗尽和零墙钟后 7，错域、坏 ABC 与 ELF 单元校验 |
| ct_cancellation_has_its_own_terminal_class_and_next_request_runs / ct_links_initializer_and_rejects_a_missing_global_table / ct_rejects_target_and_host_capability_changes / ct_reverifies_owned_slots_and_recovers / file_exchange_preserves_existing_bytes_and_admits_the_next_request | 0.028311 / 0.133068 / 0.107451 / 0.108205 / 0.030210 | 原 CT 正反控和文件交换 |
| worker::tests::a_previous_valid_response_cannot_bind_to_a_new_id_or_request_digest / gate_rejects_bad_frames_and_owner_reference_before_either_executor | 0.003122 / 0.005521 | 帧与请求绑定、错误不进入执行器 |
| trap_and_unsupported_service_recover_without_fallback | 3.856280 | 42 / 0 报 gen1.trap / mn.trap.div-zero，List<int> 要求未开的 NativeCollections 被拒，21 * 2 返回 42 |

补测上述三个输入，worker 命令 1.257、1.201、1.229s，外层退出均 0，按 outcome 判。加入永久专项后冻结 **792e217f9b5285d6a02be15deaab3c2f3f58e690**，仅新增该专项用例。专项编译 2.754s，重放完整三个用例 5.090658、2.416881、3.856280s。复用未变输入的其他组。cargo t ace-stdlib ace-aac-syntax --discover-only 77.910s，两个 Windows cfg 组均 0 例，不计通过。联测选择 0.078s。计时未单列的发现、清理含在命令内。生成 Rust 有存量命名、括号和可变性等告警（c1 为 19356），保留原诊断，未在本案重写发射器或全仓去警告。源码构建存量告警含 ace-core/ace-native 等，已对照首轮，无本案新增未处理告警。

### 里程碑双端交接

milestone=M3.5，source=auto-lang/1406-m35-spark-aac-native.md@r3 AC-01～05，revision=792e217f9b5285d6a02be15deaab3c2f3f58e690，adopted 见合入映射。inputs=§9 所列命令和样本，锁 940cb44c20a2、scripts/test-groups.toml 2f9da79214a3、scripts/fixed-tests.py b8f680ed4ce6。linux=上述 Spark 裸机 ARM64 CLI。timing=集中，W4 前，blocks=不阻塞本机普通归档，result=待验，未代发。package=本案无发行包。fallback=主线 f3dcedbb8 干净检出与匹配制备工具、原组，保留 D3 可移植入口与 D-1395-01 原限制，Windows 仅用同源 PE，拒绝混用不同版预制件。发生摘要、ABI、错误或回收回归即停止采用，隔离重建，原良品复跑。
- 1406-W1-files · Windows-native / W1 1399。Host 文件、语法身份与增量消费者。在 MSVC 新目录按 D3 原命令重制 1046、1047 semantic、适用 CT，并 cargo t ace-aac ace-aac-host ace-aac-frontend ace-aac-incremental ace-aac-syntax ace-stdlib。每组 --prepare-only / --run-prepared，核目录 Unicode、内容 NUL、路径拒绝、发布保旧、cmd.exe 7/-11/-1、标量 CST 与坏编辑恢复。Linux/WSL 排除。
- 1406-W2-native · Windows-native / W2 1400。原 Windows 完整 prepare-gen1（不置 compile-only）与 PE、runtime、DLL、受信 provider、bridge 同版，跑 ace-aac-bridge、ace-aac-gen1、ace-native 及 case-aac-gen1-language-parity，重放 hosted、plan1252_t06、真 PE COFF 时间戳与导入白名单、启动/缓存/回退。WindowsFastcall、8664、CT 7、错误源、供方错摘要拒绝，实跑 2+3*4 为 14。PE 及 1143 原完整分母均保留。
- 1406-A-linux · Aunix-x64-CLI / OS-102 V-09。共享 sysplat_lnx、旧 x64 Linux 启动和 ELF。按执行指南 §6/§10 从冻结版重制 ace-linux 与标准库，核清单及实际包摘要，在来宾重放原 1040 和 Linux 环境、进程与文件测试。补测 host_files.rs 的长键值和 argv 输入（A0 跨 64 字节的中文、后续键、前 64 字节相同的 test 参数），要求全文相等、后项可读、参数区分、缺工具 127、超时后可恢复。EM62、拒 ARM 及旧件回退。D4 本身限定 Spark，本案不交付 x64 原生 AAC，图形不涉及。

stage: work · PLAN-1406 r3 · outcome: pass · T-01～05 / AC-01～04 和 AC-05 工作部分。next: review。固定组冻结并集交 merge，Windows、Aunix 另签。

### stage: review · PLAN-1406 r3 · review_scope: final · outcome: pass

[正式复审](../../reviews/plan-1406.md) 36c655642 仅文档，实施 792e217f9，AC-01～05 通过。独立单文件 81-38 追踪到封存 fd 执行，真实 43，源、ABC、ELF 的摘要与收据相符，工作目录已回收。独立工具准备 0.147s，执行及 readelf 1.251s，重算 0.003s。T-07 接 SD-01～03 和十组冻结并集。无新增技术债，D-1395-01 的非 Windows 构建问题已在 Spark 闭合，保留 W2 回签。其他平台未签。

### stage: merge · r3 · prepared / landed / canonical_verified

复核 1404 f3dcedbb8、1405 e41242277 及两案归档。与 1407 工具冷编译 4053454 错峰约 70s，期间写复审、核树和变基。冻结前重查全机进程，空闲启动。统一检查使用完整十组、十个 nextest 调用，顺序如下表。Windows 两个零发现组及需独立预制的 Native、实链范围见 work。没有用其他案的二进制。

```bash
groups=(ace-aac-host ace-aac-bridge ace-aac-gen1 ace-aac-frontend ace-aac ace-aac-incremental ace-spark-stdlib ace-spark-platform-io ace-spark-a2r ace-spark-av)
cargo t "${groups[@]}" --select-only --out "$P/fselect"
cargo t "${groups[@]}" --prepare-only --debug-tools --out "$P/devprep"
cargo t "${groups[@]}" --run-prepared "$P/devprep/prepared.json" --out "$P/gates"
```

统一选择 0.091s。初次未显式指定 debug-tools，02:38:13 至约 02:40:07 在制备 Linux AV runner 阶段收到 SIGTERM（143，无总清单，外因未定）。第二次 146.061s，发现默认命令为 A2R 编了 release 工具。两份均未执行测试或用于签收。纠正调用方参数，显式 --debug-tools 36.730s，清单 debug_tools=true，执行 121.892s，驱动内 120.206s。封存和运行源码键均为 35a8118c0e05d67a7a1ee48209d51d0560d6c4a52d834bbde5178bed033249f0。逐组核发现与执行 exit、结果明细、errors、not_run、gate_passed，150/150 通过，13 条条件排除，0 漏跑。组内墙钟含发现、解包和清理，未单列项不从差值推断。下表不重复计入筛选范围外的同包用例。原 1384 跨端测试仍含既有 rustc 集成。未把链接器或供应方构建加入新增日常用例。

| 组 | 发现 | 执行通过 | 排除 | nextest 秒 | 组内秒 |
|---|---:|---:|---:|---:|---:|
| ace-aac-host | 15 | 15 | 0 | 2.279 | 3.143 |
| ace-aac-bridge | 11 | 11 | 0 | 0.164 | 1.191 |
| ace-aac-gen1 | 35 | 22 | 13 | 1.279 | 4.647 |
| ace-aac-frontend | 4 | 4 | 0 | 4.369 | 5.375 |
| ace-aac | 28 | 28 | 0 | 4.911 | 6.07 |
| ace-aac-incremental | 22 | 22 | 0 | 1.649 | 4.0 |
| ace-spark-stdlib | 13 | 13 | 0 | 4.315 | 9.079 |
| ace-spark-platform-io | 12 | 12 | 0 | 0.136 | 2.408 |
| ace-spark-a2r | 19 | 19 | 0 | 30.564 | 33.523 |
| ace-spark-av | 4 | 4 | 0 | 47.776 | 49.763 |

两轮 Linux 守卫前后 clean，range-diff 在 f369cff46 和 0a0f33129 上分别 8/8、9/9 等价。复审 792e217f9 → 冻结 851305f16 → 实施采用 **628c19f2a907e174caa03ec9857ecd33963b0de3**，复审文档 ff3ff7425。git merge --ff-only 由 0a0f33129 到 **1f2402e63d32ed477cbcba68f41ebb2e03908b6e**。三者非文档树完全相同，保留 1407、Notes 进度。SD-01、02、03 和 Review 最终 SHA256 前缀 f8491d8e9c3d884d、c2d83e86e6bbe700、70c31be06f23f9e1、ac36ff62404ee34d。合入后按提交核三份规范，W1/W2 和 OS-102 采用上述映射。D-1395-01 关闭 Spark 构建项，M7、D-1405-01、Windows 与 Aunix 实机资格均未代签。

[交付报告](../../reports/plan-1406.md)。归档时 T-07 尚待守卫清理。

### stage: merge · archived / cleaned · 2026-12-20 · T-07 / AC-06 · pass

归档 0ae97ff30fd5d9006ae72dd4bb98452914d960ad。报告中的真实 worker 命令在专树 1.219s 复跑为 14。主检出核 11 份文档、38 处相关引用、状态与任务计数 0.015s，D-1395-01 关闭，路线按当时已取号的 1407 和 Notes 归档同步计数。未改他案计划或分支。未推送。

清理前核两仓注册、真实路径、分支和已合入祖先、归属及清单。沿用 1391/1404 的 Linux 守卫（此机无 Windows D 盘或 pwsh），scripts/check-junctions.sh、全深度 find -type l、挂载与可读进程 cwd/exe/fd/maps 均无命中。受保护进程名为 systemd、sshd、ssh-agent、sd_espeak-ng-mb、(sd-pam)。删除统计按逻辑字节，含 Git 检出文件和硬链接路径，不折算实际磁盘释放量。

| 已移除的根 | 文件 | 字节 | 删除秒 |
|---|---:|---:|---:|
| ~/.codex/worktrees/lang-1406/auto-lang | 59202 | 30365937354 | 6.0153 |
| ~/.codex/worktrees/lang-1406/auto-down | 1376 | 27489546 | 0.0399 |
| ~/autostack/plan-artifacts/plan-1406 | 153471 | 5624650111 | 2.4012 |

专树 target（含双目标、默认 release 误制备缓存和 test-groups）、scripts/full-regression-driver/target、Python 缓存、collections_artifacts.rs 和 link_driver.rs 的旧 Native 测试写入 docs/plans/attachments/889 的 19 件 581911 字节随树清除。P 下的 tmp、inc、制备副本和日志、错误落点回收件、各轮探针、固定组和审计副本均随材料根清除。未使用外部 SDK、其他盘或独立消费根。plan-1406-dev 及空组已移除，登记更新为 deleted，无持有。

批量核对 f9486f370d8944e70cfc6c3b94907d8dddef64d9 至本次归档。1370 已有批次收据，1380/1390 沿用 1404 §9 的 Windows 主检出队列，1400 尚未交付。本案 1406 未新增十号或里程碑触发，未运行 cargo t all 或推进批次收据。至此 7/7。

## 10. 待澄清事项

无。1404、1405 的实际采用和直接 AC 外部调用限制已核。
