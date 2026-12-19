---
plan_id: PLAN-1404
status: executing
feature_name: m35-s3d-native-linux-runtime
author: [Codex]
plan_revision: 1
created_at: 2026-12-20
updated_at: 2026-12-20

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-ac]
current_step: 2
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
- [ ] T-03 work · 接 T-02，collections-runtime、platform_io_linux、linux_lang、collections_lower 接目标、页和清理，V2，AC-02。
- [ ] T-04 work · 接 T-02，sched-runtime、native 调度和发射，V2，AC-02。
- [ ] T-05 work · 合验前三项，crates/native/tests 和 §9，V1–3，AC-01–03。
- [ ] T-06 review · 冻结独立核验 §5–7 与下游负控，AC-04。
- [ ] T-07 merge · 冻结并集、两份规范、路线、归档和守卫清理，AC-05。

## 9. 复审记录

2026-12-20 · stage: new · PLAN-1404 r1 · outcome: pass · next: work T-01。按用户 S3d 直接实施授权，范围见 §0–5。flock 保护核号，33c5930bd 仅骨架与 .next-id。远端 00bea2bbb 下号 1403，本地已含 1403。1405 单独取号。

### 2026-12-20 · stage: work · T-01

专树与 §8 一致，基线 e45125549，同组 auto-down detached 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。已关联，登记 ~/autostack/plan-artifacts/plan-1404/auto-lang。Cargo.lock SHA256 2a6e07d0255d7e11b685dd6016a8484f3cd8c5f5517281eccac931aee30c6fd6。DMI NVIDIA_DGX_Spark，Linux aarch64，P=4096，rustc 1.100.1。按 1391 §6 设置 ACE_LINUX_ELF_LINKER，LLD 23.1.5 SHA256 d15019606d781d75db51731b8cd24e44146f4d61d03f3cb2e4a06ec95322bcbd，未见并发构建。原 1391 --no-run 冷编 48.141s，--include-ignored runtime_and_platform hello_and_1040 --test-threads=1 2/2，8 过滤，命令 0.523s 执行 0.36s。len/clone/等值在 ac_rt_text_scalars/own_/text_eq，char_at 在显式 MIR，twin 在平台门拒绝，中文 len_bytes 输出 3。

### 2026-12-20 · stage: work · T-02 / T-03、04 准备

ARM64 runtime-dev 以正常 panic=abort 静态库实链。Text 首败 ar 成员二字节对齐导致解析拒绝，修正后 LLD 暴露编译器 outlined atomics 依赖 getauxval。诊断 -outline-atomics 有不稳定告警且编译耗时 48.718s，未采用。按 GNU as/objdump 对照扩展 _start，在页槽后保存 auxv 基址，真实 getauxval 查找，BL 0x5c，槽仍 0x70。1391 合成栈、真页与未知键、缺库、重定位 3/3（14.961s 命令含 Text 重放仍红）。修正默认 TRACE_OPS 写入 stderr 后正常工具链 Text 五件与 twin 2/2，命令 0.707s，测试 0.57s。T-03/04 三库制备 0.554s，Native 首编 3.837s 暴露 Win wrapper 参数与旧测试调用两错，已修。1405 linux_async 在本案一次定向增量期间运行，后续避让 1405 与 Notes 009 编译，未同时启动统一门。

给 1405 的接口：Rust 运行库路径 $PWD/target/aarch64-unknown-linux-gnu/runtime-dev/lib{ac_text,ace_collections,ac_sched}_runtime.a，链接必须无 libc/CRT，collections 的 POSIX async 依赖不得从非异步根意外引入。显式 ARM 的 build_direct_ac_linux_for_target 在语言入口通过真实符号核验，非空 foreign 或 extra_libs 仍未授权为 S3d 支持。

## 10. 待澄清事项

当前无新增决定。若实际交付须改变 ABI 或下游分工，先反馈影响与所需决定。
