---
plan_id: PLAN-1406
status: executing               # drafting → executing → execution_done → reviewed → archived
feature_name: m35-spark-aac-native
author: [Codex]
plan_revision: 3
created_at: 2026-12-20
updated_at: 2026-12-20

# /auto-plan:review 逐项核过 §5 的 SD-* 后定稿（无契约变化则保持为空）：
supersedes_spec_components: []
new_spec_components: []
touched_goals: []             # 引用 docs/specs/goals.md 的 GOAL-NNN

affects: [auto-ac/aac-service-boundary, auto-ac/aac-hosted-profile, ace-migration/m2-stdlib-io]
current_step: 1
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

- [总览](../specs/overview.md) 的多后端职责按实际根 workspace 定位。[D4](../design/strategy/v06-m35-delivery-roadmap.md#d4)、[M3.5～M7](../design/strategy/aac-delivery-roadmap.md#hosts)、[59 Spark First](../design/59-aac-native-bootstrap-and-compiler-subject.md#spark-first-aac)、[83](../design/83-spark-native-linux-and-arm64.md#spark-first) 共同限定范围。
- [1395 §9](archive/1395-m35-aac-portable-development.md) 和[报告](../reports/plan-1395.md)仅证 Host 8、Bridge 1，真实请求在 execution::run 被 bridge.domains 拒绝，host_files 受 cfg 限制。D-1395-01 仍 OPEN，gen1-worker::run_chain 非 Windows 的返回分支使 None 无类型。1053 制备带 MSVC /STACK，消费端仅 PE。
- [1391 §9](archive/1391-m35-ac-aarch64-startup-and-elf.md) 主线 e61ba29f2 的显式目标、启动、静态链接与封存执行可先用。1404 fd01cdd69 只读，采用前复核主线与 §9。1398/1403 只证 AV 等已交付形状，1405 独立在途，禁止把准备能力推作 Gen1 动态装载授权。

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

- [ ] T-01 work tests/aac-gen1/src/bin/gen1-worker.rs 复现并修复 V1 / AC-01。
- [✅] T-02 work tests/aac-host/src/lib.rs、tests/host_files.rs 接 V2 / AC-02。
- [ ] T-03 work crates/aac-bridge/src/{protocol,execution}.rs、tests/conformance.rs 及 crates/native/src/{emit,linux_lang}.rs 复用 1391 标量发射，实施 V3 / AC-03。
- [ ] T-04 work T-01/03 后 tests/aac-gen1/src/lib.rs 与 worker 接 V4 / AC-04。含 aac/support/paged_file.at、aac/host/bridge/client.at、crates/aac-bridge/tests/spark_hosted.rs 与 stdlib/ace/sys/sysplat_lnx.at 的实跑阻断修复。
- [ ] T-05 work 复核主线依赖、V5 和 §9 交接 / AC-05。
- [ ] T-06 review 冻结复审 V1～5、差额和 SD / AC-01～05。
- [ ] T-07 merge V5 冻结并集及采用、落规范、归档、守卫、登记核销 / AC-06。

## 9. 复审记录

2026-12-20 stage: new · PLAN-1406 r1 · outcome: pass · next: work。用户分派见 §0，基面 0048e0a3f 与 §4 各节。核现有会话、计划、worktree 无重复，远端 master 00bea2bbb 下号 1403，v0.6-dev 下号 746，本地 1406，由 scripts/new-plan.sh 原子取号 faebc4576。master 保留分叉。未执行产品测试。

### stage: work · 执行中 r2 · 2026-12-20

- 已关联 §8 树 167fea07f，auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9。登记 P、TMPDIR=P/tmp、AUTO_PLAN_ARTIFACTS=P。全机先核 cargo/nextest、rustc、linker 等，避让 NOTES-009 3903943、3932324 和 1404 多轮门，间隙独立实施，非连续等待不计测试时间。cargo t --list 0.319s，三组 --select-only 0.082s。
- V1 原 cargo t ace-aac-gen1 --discover-only --out P/red 64.144s 首败（父 1、子 101，617/647 E0282），524790f23 将 Windows artifact 消费和生产同域，重放 8.043s 发现 34，执行 0。提供方负控随 V4 实跑。
- T-02 V2 a6b745a16。cargo test --locked -p ace-aac-host-conformance --test host_files -- --test-threads=3 首轮 22.752s（编 19.96、执行 2.75）5/6。Linux 缺工具时子进程 EXECVE 返回后 EXIT_GROUP 127（crates/av-core/src/platform_io.rs），修正 Linux 独立预期，Windows cmd.exe 与 -1 保留。重放 5.032s（执行 2.63）6/6。真实文件、拒绝、原子发布保旧重试、子进程 7/-11/127。
- V3 新的 ARM 请求在旧门 cargo test --locked -p ace-aac-bridge --test conformance -- --test-threads=2 首轮 3.257s，0/7，bridge.domains。接域后 5.460s，6/7，单导出判据不适合 _start 多导出支持件。r2 明列 native 共享发射路径，保持 1391 原入口 host-console 限制，独立核单符号和多符号对象。原基面 ARM runtime-dev 0.735s 首败 E0425 os_reserve 等，待 1404 实际采用重建。1398 04a7dff7b、1403 cbe8d459c、1405 e41242277 只交各自 AV、GNU 与回调范围，直接 AC 无动态 provider 准入。
- 本案新增实链集成只在独立入口跑。Gen1 组 34 中 15 个 gen1.rs 用例分别核 Windows 依赖、可复用编译入口和显式集成，不拿无准备的 Windows 产物伪装通过。

### stage: work · r3 真实依赖修正

V3 3.071s 7/7，执行 0.40s。主线 1404 实施 103b91dc1、落地 f3dcedbb8、归档 57a9f3563 §9，承接 1405 e41242277。专树 guarded rebase 4/4 同义。锁 940cb44c20a24f98b12b87740ff816140cd76f5d8412f83e4f9ada378ab88d05。ARM 三库 1.342s、工具 14.121s、compile-only c1 79.309s。Auto 目标导入改用 #in，实跑 first 对 2+3*4 在 2.370s 报 gen1.compile，进程成功却无报告。strace -e trace=%file 0.187s 见 AAC1047_INPUT 届第 64 字节截断，OUTPUT 误写 P/../auto（14 B ERROR os.read，SHA256 4b22d0881a04f610d5ccae39ca760760d7377159bdb00dfdb234113556515555，核归属移 P/truncated.report）。Auto 原生 Host 首败命令 16.413s 含准备，执行 1.47s exit 80，allocs=frees=1915。跟踪先误选 .d 未执行，改用可执行件 1.92s 见 execve 路径截到 ace-。两个实证同源于 Linux 平台 t64 单层固定遍历。r3 在原 D4 范围修复必要调用路径并增加 SD-03，旧失败保留，原运行时、MSVC 和预算不变。

## 10. 待澄清事项

暂无用户决策。运行时依赖由 T-05 核 1404 实际采用，缺口未闭则保持 executing。
