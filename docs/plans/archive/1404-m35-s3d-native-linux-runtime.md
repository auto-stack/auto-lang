---
plan_id: PLAN-1404
status: archived
feature_name: m35-s3d-native-linux-runtime
author: [Codex]
plan_revision: 1
created_at: 2026-12-20
updated_at: 2026-12-20

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: [docs/specs/auto-ac/linux-native-platform.md, docs/specs/auto-ac/source-console-output.md]
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-ac]
current_step: 7
total_steps: 7
---

# [PLAN-1404] m35-s3d-native-linux-runtime

## 0. 变更摘要

M3.5 S3d · Spark 直接 AC 静态 ELF 接入目标运行库。用户明确授权本会话在 auto-lang 立项、实现、验证、独立复审、本地合入归档清理，禁止推送及对外发送。无须等待另案。

## 1. 目标

受检源码直接生成 ARM64 机器码，真实运行字符串、集合、错误清理、调度、系统 I/O 与平台 shim。保留 x86-64 结构、旧接口、错件拒绝和失败恢复。交 S3e、D4、S4c 可重建入口。

## 2. 架构方案

延续 TargetDesc 和 1391 启动。按实际导入和语言车道选择同目标 no_std 库，校验归档再链接，审计静态 ELF 后才发布。按 auxv 页大小分配。与旧 x86 共用 lowering 和清理协议。保持未交付车道具名拒绝。

## 3. 技术栈

Spark ARM64 Ubuntu、rustc/Cargo runtime-dev 与 test、Cranelift、GNU 兼容 ld.lld、readelf、objdump。Linux 内核系统调用及 AAPCS64。

## 4. 需求分析与背景调查

据 docs/design/strategy/v06-m35-delivery-roadmap.md §2、docs/design/83-spark-native-linux-and-arm64.md §4、docs/guides/m35-spark-execution.md §1–4、9、docs/specs/overview.md 的 experimental auto-ac、下列两份规范和 docs/reports/plan-1391.md。1391 归档 §6、9 复审 d5fcda217 与主线 86b2a13ff 的 crates/native 相同，采用 e61ba29f2，后续 1403 修改了 emit/lower/foreign_lower，基线取本地主线 25f6698e0 后的簿记，不取分叉的 origin/master。

console_native_build_elf_for_target 对显式 text/platform 先拒，link_aarch64_elf 按实际导入补拒。linux_lang 的受检入口门后仍进 x86。text-runtime 有 ARM syscall 但页常量 4096，collections-runtime、sched-runtime Linux 限 x86。1405 负责回调和 POSIX 异步，保留其增量，本案只动同步系统层、目标与运行库集成。S3e 的全量语言、B10、D4 编译器与 S4c 的异步签收分开。

## 5. 详细设计

从实际未定义符号核 Text 导入，拒绝缺件、错 ISA、未知运行库，纯字节长度无库可用。复用同源静态库，集合与调度各自内嵌 text，避开多份 panic。显式传目标到单元、wrapper、shim、链接和收据。区分线程退出和进程退出，错误后核实际释放及后续重跑。保留原平台、原 ELF 入口。合入按最新主线增量更新交付路线 §2 和报告。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-ac/linux-native-platform.md | ARM Runtime 未交付 → 明确目标库、平台、车道和拒绝 | 约束实际链接与执行 | AC-01、02、03 |
| SD-02 | modify | docs/specs/auto-ac/source-console-output.md | 隐式运行库拒绝 → 已验 Text 和平台准入 | 明确输出与缺件 | AC-01、03 |

## 6. 测试设计

以下初始未执行。work 用 cargo test --locked -p ace-native --test spark_elf_1391 和新增 spark_runtime_1404，显式预制 runtime-dev 三库、1391 两观察器和 gcc-ld/ld.lld，集成用 --include-ignored --test-threads=1。V1 先实测 len、clone、等值、char_at 拒绝与中文 len_bytes 成功，接库后逐字节比对 UTF-8、标量数、释放。V2 运行容器增删读写、正常与错误退出、调度跨线程传值及 drain、平台文件系统写读和失败，核页大小、清理、真实返回值。V3 用错机、错库、未知导入和旧产物验证拒绝与恢复，readelf 独立核 AArch64 与 EM62 和无动态依赖。review 复跑关键控制。merge 核冻结并集，含 --lib、spark_object_1390、1391、1404 和 cargo t ace-spark-platform-io ace-spark-av。按实际影响补组，Windows ace-native/语言及 x64 ace-linux 交 W2、OS-102，逐例时长、发现与排除入 §9。

### Spark 重建

在同组真实 auto-down 旁、auto-lang 根目录，按执行指南 §1 设 M35_SCOPE、PLAN_NO、RUN_ID 与全新 P。下列命令都在实施树运行。目标缓存留树内。逐项记录 rc、时间和计数，集成用例只消费已制备库、链接器及观察器。源码、预期与授权在 crates/native/tests/spark_runtime_1404.rs。

```bash
export ACE_LINUX_ELF_LINKER="$(rustc --print sysroot)/lib/rustlib/aarch64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
export TMPDIR="$P/tmp" M35_ABI_DIR="$P"
mkdir -p "$TMPDIR"
export M35_RUNTIME_DIR="$PWD/target/aarch64-unknown-linux-gnu/runtime-dev"
export M35_X86_RUNTIME_DIR="$PWD/target/x86_64-unknown-linux-gnu/runtime-dev"
export ACE_LINUX_TEXT_OBJECT="$M35_RUNTIME_DIR/libac_text_runtime.a"
as -o "$P/abi.o" crates/native/tests/cases/spark_abi_1391.s
as --defsym synthetic=1 -o "$P/synthetic.o" crates/native/tests/cases/spark_abi_1391.s
for cpu in aarch64 x86_64; do
  cargo build --locked --profile runtime-dev --target "$cpu-unknown-linux-gnu" -p ace-text-runtime -p ace-collections-runtime -p ace-sched-runtime
done
tests=(--lib --test spark_object_1390 --test spark_elf_1391 --test spark_runtime_1404)
cargo test --locked -p ace-native "${tests[@]}" --no-run
cargo test --locked -p ace-native "${tests[@]}" -- --list
cargo test --locked -p ace-native --lib --test spark_object_1390 -- --test-threads=3 --skip closures_incremental::tests::audit1027_utf_02
cargo test --locked -p ace-native --lib -- --ignored plan1385_v04_real_linked_elf_audit_and_publish_explicit
M35_ELF_OUT="$P/1391" M35_RUNTIME_OUT="$P/1404" cargo test --locked -p ace-native --test spark_runtime_1404 --test spark_elf_1391 -- --include-ignored --test-threads=1
readelf -hW -lW -dW -sW "$P/1404/"*.elf
groups=(ace-spark-platform-io ace-spark-av ace-spark-stdlib)
cargo t "${groups[@]}" --prepare-only --out "$P/prep"
cargo t "${groups[@]}" --run-prepared "$P/prep/prepared.json" --out "$P/verify"
```

逐例从同次 --no-run 输出取对应二进制，--list 后 --exact <case> --include-ignored --nocapture，单进程外墙钟计入子进程与析构。1391 的 ABI 探针随本案重制，入口 BL 为 0x5c，绝对地址槽仍为 0x70。工具路径取真实 sysroot，不用 rust-lld 通用驱动替换 GNU 名称。

## 7. 验收标准

- AC-01 work/review · V1 实际链接受检 MIR，正确输出、无诊断串扰、无解释器替代。
- AC-02 work/review · V2 原生真进程，页、容器、错误清理、调度与 I/O 分别验证。
- AC-03 work/review · V3 错件与未交付路径拒绝，静态、原目标和回退可核，两端交接完整。
- AC-04 review · 独立核代码、反例、债务和规范来源。
- AC-05 merge · 冻结门、采用、沉淀、归档、清理可对账。

## 8. 执行步骤

专树 ~/.codex/worktrees/lang-1404/auto-lang，plan-1404-dev。进度仅主检出本文件维护。

- [✅] T-01 work · 登记与 1391 V1 基面，核 ld.lld、console、link_driver，AC-01。
- [✅] T-02 work · 接 T-01，crates/native/src/{mn_target,link_driver,console}.rs 和 text-runtime，V1、V3，AC-01。
- [✅] T-03 work · 接 T-02，collections-runtime、platform_io_linux、linux_lang、collections_lower 接目标、页和清理，V2，AC-02。
- [✅] T-04 work · 接 T-02，sched-runtime、native 调度和发射，V2，AC-02。
- [✅] T-05 work · 合验前三项，crates/native/tests 和 §9，V1–3，AC-01–03。
- [✅] T-06 review · 冻结独立核验 §5–7 与下游负控，AC-04。
- [✅] T-07 merge · 冻结并集、两份规范、路线、归档和守卫清理，AC-05。

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1404 r1 · outcome: pass · next: work T-01。按用户 S3d 直接实施授权，范围见 §0–5。flock 保护核号，33c5930bd 仅骨架与 .next-id。远端 00bea2bbb 下号 1403，本地已含 1403。1405 单独取号。

### 2026-12-20 · stage: work · T-01

专树与 §8 一致，基线 e45125549，同组 auto-down detached 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。已关联，登记 ~/autostack/plan-artifacts/plan-1404/auto-lang。Cargo.lock SHA256 2a6e07d0255d7e11b685dd6016a8484f3cd8c5f5517281eccac931aee30c6fd6。DMI NVIDIA_DGX_Spark，Linux aarch64，P=4096，rustc 1.100.1。按 1391 §6 设置 ACE_LINUX_ELF_LINKER，LLD 23.1.5 SHA256 d15019606d781d75db51731b8cd24e44146f4d61d03f3cb2e4a06ec95322bcbd，未见并发构建。原 1391 --no-run 冷编 48.141s，--include-ignored runtime_and_platform hello_and_1040 --test-threads=1 2/2，8 过滤，命令 0.523s 执行 0.36s。len/clone/等值在 ac_rt_text_scalars/own_/text_eq，char_at 在显式 MIR，twin 在平台门拒绝，中文 len_bytes 输出 3。

### 2026-12-20 · stage: work · T-02 / T-03、04 准备

ARM64 runtime-dev 以正常 panic=abort 静态库实链。Text 首败 ar 成员二字节对齐导致解析拒绝，修正后 LLD 暴露编译器 outlined atomics 依赖 getauxval。诊断 -outline-atomics 有不稳定告警且编译耗时 48.718s，未采用。按 GNU as/objdump 对照扩展 _start，在页槽后保存 auxv 基址，真实 getauxval 查找，BL 0x5c，槽仍 0x70。1391 合成栈、真页与未知键、缺库、重定位 3/3（14.961s 命令含 Text 重放仍红）。修正默认 TRACE_OPS 写入 stderr 后正常工具链 Text 五件与 twin 2/2，命令 0.707s，测试 0.57s。T-03/04 三库制备 0.554s，Native 首编 3.837s 暴露 Win wrapper 参数与旧测试调用两错，已修。1405 linux_async 在本案一次定向增量期间运行，后续避让 1405 与 Notes 009 编译，未同时启动统一门。

给 1405 的接口：Rust 运行库路径 $PWD/target/aarch64-unknown-linux-gnu/runtime-dev/lib{ac_text,ace_collections,ac_sched}_runtime.a，链接必须无 libc/CRT，collections 的 POSIX async 依赖不得从非异步根意外引入。显式 ARM 的 build_direct_ac_linux_for_target 在语言入口通过真实符号核验，非空 foreign 或 extra_libs 仍未授权为 S3d 支持。

### T-03、04 · V2、V3 / AC-02、03

运行库 5a1ad0970，Native 7b623f682，旧门适配 ed24a1e73、fd01cdd69e4045cbe6c6b8c340585375ca4df389。接入真实语言/项目和标准库入口，原 JSON 不增字段，Rust Ready 增非序列化 link，外部按字段穷举需使用 .. 或接收 link。普通标量、闭包、集合、调度沿原路由，控制台和语言都按实际导入核库，归档快照与收据同源。ARM 语言 keep 无 foreign/extra_libs。主机 asm-generic/unistd.h 与 1382 表核对 arm64 读写 63/64、fstat 80、clone 220、futex 98、mmap/munmap 222/215、mprotect 226、madvise 233。静态启动取 auxv，未采用不稳定 target-feature。

- 首次联合编译重放 7.993s。初次 1404 7 项 5 绿，fail 源实际进入 collections，故按实际 lane 核 MN-LANG-ERROR、完整分配回收与 73 认证。调度局部函数地址触发 Aarch64AdrPrelPgHi21，切换远引用后仍被单导出门拒。8 项 7 绿，错误线程单测同败。按 thunk 真实作用域改 ARM Local，保留出口检查。重放两项 2/2 用 0.28s，后 12/12。strace -f 观察 3848433 clone → 3848434，父线程 write 42+LF，子线程 exit 0 后 munmap 同址 1048576 成功，exit_group 0。实际归属与子项核对，未用 AV/A2R 代跑。
- 两次各等待 50s 避让 Notes 009、1405，另待 35s、50s、25s，等待不计执行。§6 V2 新增标准库 std.file 读写与空授权负控，故补 ace-spark-stdlib（仅 Spark 影响并集）。Cargo t --list / 三组 --select-only 0.286/0.068s，选择不计通过。全量 Windows 和 x64 现场交接另列。
- 预制三库 ARM 0.677s、x86 0.558s。库 SHA256 前 16 位（Text、Collections、Sched）ARM 0df6d1f91015ef84、a6fb179cc9cbba3a、cd99f762fcc2340e，x86 f26ec2c1a08998f1、dd47b381e4852b51、e801aa634656d9fd。1390 explicit_isa_and_stage_guards 首败 4/5，1385 实链首败 0/1，原断言要求 Runtime 未交和 twin 不可链接。前者新增缺库拒绝，后者核双目标或无 ISA 拒绝，保留改头错件和发布回滚。冻结重放见下。

### 里程碑双端交接 · M3.5 · auto-lang / PLAN-1404 r1 · AC-01～03

来源 revision=fd01cdd69e4045cbe6c6b8c340585375ca4df389。采用映射见 merge。输入按 §6、T-01，固定组配置与驱动 SHA256 前缀 2f9da79214a3、b8f680ed4ce6。host/target/run=Spark aarch64-unknown-linux-gnu CLI，无窗口。发行包无新增。下列实际目标执行均待里程碑，不阻塞本机实现。发现错误 ABI、页/所有权、协议或清理回归即停用该候选，回退至 25f6698e0 和同版本锁与库，以隔离目录重建旧 x64 或 ARM 最小 1391，勿在 ARM 上冒用 x64。

- 1404-W2-native · Windows-native · W2 1400。核共享发射、任务入口、集合与 Text。按 1400 §6 在 Windows 运行 cargo t ace-native 和 case-ac-language-parity，核 audit1027_utf_02、sched_m2_1067、lang_error_t03_1170、collections_source_tier。预期 COFF 8664、WindowsFastcall 和 Win32 后端保持，中文值两标量六字节，列表读清与任务问答 42，工作线程 fail 73 带 nonce，错误前后资源清零、拒绝 ELF。排除 Linux/WSL。
- 1404-A-runtime · Aunix-x64-CLI · OS-102 V-09。按指南 §10 在冻结同版重制 ace-linux x64 语言/标准库与 1040。旧 API 和显式 LINUX_X86_64 交 EM62 静态、无动态装载、twin 单 LF/7，List<int> 42，List<Str> 清空、错误释放归零，任务应答/工作线程失败、std.file 文件内容 41 e4 b8 ad 00 5a，错误机器不得替换良品。实际重放保留旧包与完整 Linux 用例集合，Spark 仅核同源 x64 链接、结构和拒绝，不能代签。Windows、Aunix 不等价历史收据不复用。
- S3e 接 §6 单文件、工程、包与 1375 同源清单，继续核完整语言、标准库和 B10。D4 可复用已核目标入口、_start、三库、平台和 run_aarch64_elf，仍须单独证明服务、CTE 与 Gen1。1405 S4c 可复用静态运行库与 ARM 机器检查，S3d 不把 Linux GNU 的动态 provider、pthread 或回调开成静态依赖。AV 互调与直接 AC 分开，非空 foreign/extra_libs 仍拒绝。

### stage: work · r1 · outcome: pass · execution_done · T-01～05

fd01cdd69e4045cbe6c6b8c340585375ca4df389，工作树 clean，依赖同 T-01。按 §6 在本机空闲窗口运行，主线与基线差异仅文档。1405 与 Notes 错峰，最终 Native 门前等待 25s，固定组前重新核占用，未见并行 Cargo。逐例重放前等待 1405 制备 35s。下面为真实命令 rc=0，执行含清理，未另计清理。

| 模块 | 发现与结果 | 制备/发现 (s) | 执行与整命令 (s) |
|---|---|---|---|
| Native 并集 | 57+5+10+12，实跑 82，1 SDK 转 W2，1 PLAN1385_LEGACY_STORE 专项无旧输入未跑 | 3.582 / 0.130 | --lib 54/54 0.37、1390 5/5 0.79，命令 1.304。1385 原 ignore 双架构另 1/1 0.18，命令 0.313。1391 10/10 3.00、1404 12/12 2.87，命令 6.027 |
| ace-spark-platform-io、ace-spark-av、ace-spark-stdlib | 12/12、4/4、13/13，排除/未执行/错误均 0，stdlib 另有不同表达式未选 2179，不计通过 | 准备总 85.381，发现计入各调用 | nextest 0.118、46.660、4.561，调用 2.295、48.463、9.001，整命令 61.201。gate_passed=true，三次 child_validation.valid，results.json SHA256 8581a5af94a48fcfdaf343e7b563ee78c68b3d02610fe91f3d2c99b485a62ba3 |

readelf -hW -lW -dW -sW 核导出 8 件 EM183、1 件 EM62。全部 _start、静态、无动态段。代表 SHA256 前 16 位，集合 9dc31c1c02b57bd3，未捕获错误 428c23cc0281bb62，应答 56695f3a74bdb4ba，系统包 4024476c95aa04c6，x86 e92178cd13dc4ecc。集合错误与正常均核 live、bytes、invalid、arena_live、arena_invalid、text_metadata 为零，allocs=frees 非零，arena_peak 按页对齐。文件真读写，空授权先拒。错库、跨架构和保旧恢复通过。

同批 test 二进制逐例重放 44/44，外墙钟 9.418s。下列新增和改变义务全部在 10s 内，详见同名断言。

| 目标 | case | 含清理秒 |
|---|---|---:|
| spark_elf_1391 | runtime_imports_require_preparation | 0.110848 |
| spark_elf_1391 | stack_pages_syscalls_and_return | 0.115074 |
| spark_elf_1391 | support_symbols_and_relocations | 0.003273 |
| spark_runtime_1404 | collection_error_cleanup | 0.254741 |
| spark_runtime_1404 | collection_ownership | 0.202300 |
| spark_runtime_1404 | language_error | 0.203622 |
| spark_runtime_1404 | machine_mismatch_and_recovery | 0.236213 |
| spark_runtime_1404 | pages_file_io_and_errno | 0.167283 |
| spark_runtime_1404 | platform_twin | 0.150467 |
| spark_runtime_1404 | project_entry | 0.161562 |
| spark_runtime_1404 | scheduler_error_thread | 0.192277 |
| spark_runtime_1404 | scheduler_owned_state | 0.194974 |
| spark_runtime_1404 | scheduler_reply_and_drain | 0.192798 |
| spark_runtime_1404 | stdlib_round_trip | 1.152936 |
| spark_runtime_1404 | text_imports | 0.519199 |
| spark_object_1390 | explicit_isa_and_stage_guards | 0.090784 |
| ace_native | mn_target::plan1385_tests::plan1385_v02_arm_runtime_stage_is_now_delivered | 0.002753 |
| ace_native | mn_target::plan1385_tests::plan1385_v02_arm_stubs_are_distinct_from_legacy_support | 0.009252 |
| ace_native | mn_target::plan1385_tests::plan1385_v02_linux_build_doors_refuse_aarch64_without_outputs | 0.002944 |
| ace_native | mn_target::plan1385_tests::plan1385_v04_real_linked_elf_audit_and_publish_explicit | 0.182409 |
| ace_native | mn_target::plan1385_tests::plan1385_v04_runtime_library_admission_refuses_foreign_machines | 0.105177 |

复审核实际 ARM 车道、窄接口、故障与双端交接。固定组可按完全相同输入复用，若 1405 先合入需重验受影响部分。

### stage: review · review_scope: final · r1 · needs_fix

首轮 fd01cdd69 见 [复审](../../reviews/plan-1404.md)。AC-03 发现显式 x86 标准库准入优先级缺口。退回 work 修入口并补同源负控，保留原有验证。

### stage: work · r1 · 修复通过 · execution_done

R1 反例在空授权 Linux 包给显式 x86 传 ARM 库，实际 mn.unsupported.host.unauthorized 抢在错库前，退出 101，0.59s，命令 3.943s，等 Notes 50s。79af3e31e66fe426f6b1883138f5d84dd4d27b1f 将显式双向机器校验前移，旧 build_stdlib_ac_linux 保持原顺序。永久 stdlib_round_trip 对两种错件均核目标诊断与零文件，同机正确库仍须授权。重制 7.227s，定向 2/2 命令 1.535s，执行 1.37s，44/44 独立逐例重放 9.910s。新增 12 项按上表顺序为 0.198795、0.205944、0.194688、0.233594、0.178044、0.164491、0.164019、0.223817、0.225379、0.194957、1.158048、0.592994s，全部含清理。T-05 完成，取代 fd01cdd69 的实施交接。本案未改 1405 已临时合测的库符号。

### stage: review · review_scope: final · pass · 第二轮

reviewed_commit=79af3e31e66fe426f6b1883138f5d84dd4d27b1f，计划 bc17cdd3c r1。Codex 在本会话独立检查实施树和负控，无外部分派。复审 7 项含两个预期失败 2.626s，等 1406 35s。R1 已闭合，AC-01～04 通过。[正式记录](../../reviews/plan-1404.md) 冻结 SD-01、02。下一步 merge。

### stage: merge · prepared · 1405 主线差额复核

首次 guarded rebase 到 83b481318，range-diff 7/7 等价，非文档同 79af3e31e，规范与复审后 7f1d7025f。等 Notes 50s 后 ARM/x86 三库 0.457/0.471s，制备与发现 5.300/0.170s。库 54 和对象 5 命令 1.352s，双目标实链 1 命令 0.349s，1391 10 与本案 12 命令 6.531s，均通过。三组 27.713s、再等待 15s、运行 62.182s，12/4/13 绿。收据 SHA256 409f7bb3649833580bc14051bcdfd50ce7360ea32d805ae478f8163ad749af79。此时 master 已先进 1405，落地前检查停止，不把此轮作为新主线结果。

- 最新代码基线 e41242277ee96a5297e13829713b84663fca33bf 已含 1405。二次 guarded rebase，range-diff 8/8 等价，候选 970dd14c8ae0febba8c265b82663f826f853330c，实施 83e0a26c2d7087c1b3599a80ef89dd40b4b379a0。重叠仅 emit.rs 的外部检查与本案远引用、collections-runtime/src/lib.rs 的端口抽取与本案系统层，按符号各自保留。Cargo.lock SHA256 940cb44c20a24f98b12b87740ff816140cd76f5d8412f83e4f9ada378ab88d05。静态库重制 SHA256 前缀 Text、Collections、Sched，ARM 79faff23424bc157、5a9abab1c7cabd29、24fb8607c7237e07，x86 43d7963c5f882b1a、12c6223445710f9f、99323eab7d60bb98。
- 等 1406 10s 后按 §6 重跑。三库 1.261/1.146s，Native 制备 38.614s，发现 0.164s。库 54/54 0.41s 和 1390 5/5 0.85s，命令 1.422s。原 ignore 实链 1/1 0.20s，命令 0.368s。1391 10/10 3.06s 和 1404 12/12 3.22s，命令 6.450s。84 发现、82 通过，SDK 与旧库专项仍未执行。44 项按前法实测命令 9.506s，新增 12 用例按上表顺序分别 0.197391、0.203429、0.201135、0.270601、0.188243、0.166721、0.151835、0.165636、0.196826、0.198752、1.223666、0.508734s。cargo test --locked -p ace-av --test linux_async -- --test-threads=1，1/1，制备 8.07s，执行 0.03s，命令 8.137s。以上全部退出 0，未分计清理。无新编译警告，Collections 仅余存量 munmap。
- 独立 readelf 再核 9 件，EM183 八件、EM62 一件，无 INTERP、DYNAMIC、NEEDED 或 pthread_。集合 afa6f57969b17f66、错误 7f5fc26de4a24d4b、应答 56695f3a74bdb4ba、系统包 1f158a7ae587b04a、x86 c1686b244d208751。D-1405-01 维持 OPEN，端口单测未算作直接 AC 外部 provider。D4 已由 1406 认领，仍以本案最终采用提交为准。

### stage: merge · landed / canonical_verified · 采用和冻结验证

- 1405 差额后，首轮固定组准备 49.369s、运行 62.186s。12、4、13 分项通过，父命令 rc=1，gate_passed=false，本轮无效。运行期间 02:19:02 提交复审补文导致 HEAD 970dd14c8 → 5cfd2acee，唯一差异 docs/reviews/plan-1404.md 增 6 行。按 scripts/fixed-tests.py 的 checkout_state 复算摘要 f2d5ddcf9e32 → a450ff5c7746，命中 code/config/inputs changed during execution。失效 results.json SHA256 53befbd1bf99acab3d32caa56971293fe1f6062c9a2a0906030cf27a81d1b06e。
- 等 Notes 15s 后冻结 5cfd2acee8b6b925b8b26708f7f6db9ecd4febe6，按 §6 全新准备 5.135s、整命令 61.899s（驱动 61.001s），两次 rc=0。ace-spark-platform-io、ace-spark-av、ace-spark-stdlib 选中/实跑/通过 12/12/12、4/4/4、13/13/13，排除、未跑、错误均 0。标准库表达式外另 2180 条跳过，不计通过。nextest 执行 0.139、46.682、4.387s，含发现与清理调用 2.451、48.606、9.379s。三次 child_validation.valid=true、gate_passed=true，最终 results.json SHA256 fedaa7cd181fe27cff0fefb90585d493d0ac20cdd2d4f68bb68ff23b96866baa。沿用同源码同锁的 Native、linux_async 和静态件复核。只验本案涉及的 Spark 固定组与直接执行入口。
- 主线 e41242277 → d597d077c67088f2a1205a5f9ff9f03e2407fef8 仅计划与报告。Linux 守卫前后 clean，最终 rebase 9/9 range-diff 等价。两端交接最终以 103b91dc14a01c2268dd7ec7181931a7aaef0abf 为实施来源，承接复审 79af3e31e、差额 83e0a26c2。git merge --ff-only plan-1404-dev 本地落地 f3dcedbb879eab720e1505342cd4d386cb32b467，核对非 docs 与差额实施一致，Cargo.lock、async_port 与 1405 一致，未纳入远端分叉。Native 和系统层共用符号可据此交 1406，未改 D-1405-01 归属。
- SD-01、02 在 157e91a80，逐字核对采用版与 5cfd2acee。docs/specs/auto-ac/linux-native-platform.md SHA256 6cc057965d32e2ba0c0c993f622522a5ddfe9d549c9b5ef636d3a6b0352545d3，docs/specs/auto-ac/source-console-output.md SHA256 b864db1cfd6a523a639f0cce858721287b8a7fa42d69ecd90eab01809220bddc。[复审](../../reviews/plan-1404.md) SHA256 a2be3607df09b1eebe0bb12acdd0a3cabaf1b08393546edc6f18cd7183df57fc。[报告](../../reports/plan-1404.md) 与 [M3.5 路线](../../design/strategy/v06-m35-delivery-roadmap.md#s3d) 随归档交付。T-07 余归档和清理对账。

### stage: merge · archived / cleaned · pass

归档 57a9f35636cf41eb0fba377d25220c532caee763，7 份文档 292 个本地引用检查 0.041s，未见失效项。报告 SHA256 df478453791204f89824390ccd794cc15f257fa1648c41c42ebc6faade6a4552。Design 83 与 M3.5 路线 r17 的归档版 SHA256 分别为 85ba084f1841f23376fd022412b5df764f6b6a5f4b09f69aba44ff079d44d855、92d7eb231a296653935ff10c22d3ff9c702e89f776fbf2ede4bb18d678461b56。按执行中 1406 和 Notes-009、已交 1403/1404/1405 与 OS-103 复核，45 个交付单元中 40 已立项，32 已归档。

按 1391 同机做法在 Linux 运行 scripts/check-junctions.sh，另核路径父链、Git 注册与祖先、工作区状态、文件类型、全深度链接、挂载和同用户可见进程占用。无 D 盘或 pwsh，未运行 Windows 脚本。三处 clean，无可见占用，终检共 0.5892s。按实际文件大小计数如下。

| 原路径 | 文件数 | 字节数 | 删除秒 |
|---|---:|---:|---:|
| ~/.codex/worktrees/lang-1404/auto-lang | 40984 | 17489282686 | 3.2694 |
| ~/.codex/worktrees/lang-1404/auto-down | 1376 | 27489546 | 0.0395 |
| ~/autostack/plan-artifacts/plan-1404 | 721 | 2609728032 | 0.4284 |

已移除 plan-1404-dev 与空组。构建 target、scripts/full-regression-driver/target、脚本缓存和旧 Native 测试在专树 docs/plans/attachments/889 下写的 95 件 2909555 字节随树清除，未入库。实测 ELF、探针、日志、固定组、复审反例、TMPDIR 均属表中 plan-1404/auto-lang，整目录删除。未创建外部安装、其他盘、Windows、来宾或发行包副本，无本案保留件，.retention/policy.json 已登记删除。T-07 和 AC-05 通过。

已核批量记录 covered_commit=f9486f370d8944e70cfc6c3b94907d8dddef64d9。1370 收据随 e0ecdfbb3 归档，后续 1380、1390 按 1398/1403/1405 原交接归 Windows 主检出调度。1400 未交付，1404 无新增十号或里程碑触发，未跑全批、未推进收据。双端待验和 D-1405-01 按 §9 交接，无推送。

## 10. 待澄清事项

当前无新增决定。若实际交付须改变 ABI 或下游分工，先反馈影响与所需决定。
