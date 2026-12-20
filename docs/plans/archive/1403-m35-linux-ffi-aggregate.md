---
plan_id: PLAN-1403
status: archived
feature_name: M3.5 S4b · Linux 结构体按值调用
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/auto-abi/linux-dynamic-scalar-provider.md, docs/specs/auto-abi/ffi-capability-gap-audit.md]
new_spec_components: [docs/specs/auto-abi/linux-aggregate.md]
touched_goals: []
affects: [auto-abi, auto-av, auto-native]
current_step: 7
total_steps: 7
---

# [PLAN-1403] M3.5 S4b · Linux 结构体按值调用

## 0. 变更摘要

承接用户分派的 S4b 完整交付，Spark 主办，限本仓，不推送。授权基线 57b21cb87，单独接收远端 fbaf3b975 的 Windows 1402 占号及计划，086056edd 原子取号。OS-100、UI-277、OS-103 独立，重构建错峰。

## 1. 目标

以相同原型的两种编译器、双向消费者及受检调用证明 AAPCS64 聚合按值行为。交付 SysV 分类、分发与交叉制备。消除 D-1398-01。保留 Win64 及原有拒绝边界。

## 2. 架构方案

在 foreign-contract 以目标和已验自然布局分类。AV 依进程选帧，按签名分配参数和回收返回值。核 Native 已开放目标的签名及发射，禁止 Linux 聚合套用 Win64。不能安全表达的静态路径显式拒绝，不扩展 1391 的运行时。

## 3. 技术栈

Rust debug/test、C、现有受检 AV/MIR 与 Cranelift，Spark AArch64 GNU，X1 Zig 交叉 x86_64 GNU。无 GUI 要求。

## 4. 需求分析与背景调查

依据 docs/specs/overview.md、docs/design/83-spark-native-linux-and-arm64.md §1.1 与 FFI、docs/design/strategy/{v06-m35-delivery-roadmap.md §2 S4b, ace-ffi-completion-roadmap.md FFI-4A.2}、docs/plans/archive/1398-m35-linux-ffi-scalar-provider.md §9、docs/plans/KNOWN-DEBT-AND-RISKS.md D-1398-01、docs/specs/auto-abi 下 checked-source-foreign-calls 和 SD-01/02。1391、1398 已在本地归档。当前 manual.rs 限 ARM 同步标量，foreign_exec.rs、native/src/{foreign_lower,lower}.rs 仍按 Win64 处理结构。av.rs 有 RecVal 与 CVal 桥，不能仅验证打包字节。

## 5. 详细设计

ResourceSig / CStructDef → manual 与动态准入 → AV 来源编译、MIR 校验、ForeignStubTable、同步帧 → C 或 Rust → CVal 解包。借用和结果缓冲活至调用结束，失败不发布。保留签名、能力、逻辑与物理 16 槽上限和更严条件，不引入变参、回调、异步、DLL 生命周期、源语言扩展或新目标。ARM 同类 1～4 个 f32/f64 含嵌套和数组先判 HFA，普通 ≤16B 按 GP，大对象副本和 x8。SysV 合并每八字节 INTEGER/SSE，两组不足整参上栈，MEMORY 参数按值、返回隐藏首指针。按实际 ISA 审查 Native。旧 Win64 profile 和摘要兼容。路线状态只更新 S4b、L-02 及债务。

### 规范增量

| delta_id | 操作 | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-abi/linux-dynamic-scalar-provider.md | ARM 仅标量 → 增同步结构入口 | 准入 | AC-02 |
| SD-02 | modify | docs/specs/auto-abi/ffi-capability-gap-audit.md | L-02 单规则 → 分目标列交付和剩余 | 覆盖 | AC-02/03 |
| SD-03 | add | docs/specs/auto-abi/linux-aggregate.md | 新增分类、调用与拒绝、平台验证边界 | 复建 | AC-01～03 |

## 6. 测试设计

以下初始未跑。work 先 cargo test --locked -p ace-av-core --lib ffi_2a_repr_c_struct_and_enum_dynamic_dispatch_and_boundaries (V-01)，保持旧例。V-02 分类、整组溢出与回滚，跨两种 ABI 和 Win64，非法布局、超槽或不支持签名、错实参必须在调用前拒绝。V-03 新增显式制备器及集成测试，Small3 10/20/30 → 11/22/33、异质、浮点同类、超 16 字节、嵌套、标量相邻及返回的独立常量，C↔Rust 两方向，受检源及表调用。V-04 1398 原标量、Native 路径判据与 X1 --no-run，核 ELF、身份和交接。新增单例含清理 ≤10s，不在测试内编译。review 重核正反例，merge 冻结 cargo t ace-foreign-contract auto-bindgen，审计 ace-av/ace-abi/ace-native 混合组按 1398、1391 拆出 Spark 受影响可执行集成，列排除，不计作整组通过。

## 7. 验收标准

- AC-01 work，V-01 先红后绿，V-03 跨编译器值一致。
- AC-02 work，V-02/03 对目标、参数和返回分类生效，反控有效，无 Win64 改约。
- AC-03 work，V-04 同版标量和受影响消费者无回归，W2、OS-102 各列未验和复建。
- AC-04 review，核冻结差异、健康、遗漏、SD 和用例成本。
- AC-05 merge，冻结门、快进、归档、守卫清理、批量到期核对。

## 8. 执行步骤

主检出唯一计划，实施树 /home/zpm/.codex/worktrees/lang-1403/auto-lang，plan-1403-dev，同组 detached auto-down。暂存 /home/zpm/autostack/plan-artifacts/plan-1403/auto-lang。

- [x] T-01 work · 基线及 V-01，核 crates/av-core/src/foreign_exec.rs，AC-01。
- [x] T-02 work · 接 T-01，crates/foreign-contract/src 新分类、manual.rs 及 Native 两入口，V-02，AC-02。
- [x] T-03 work · 接 T-02，foreign_exec.rs 和 Linux 帧，V-01/02，AC-01/02。
- [x] T-04 work · 接 T-03，crates/av/{examples,tests} 新夹具及 V-03，AC-01/02。
- [x] T-05 work · 接 T-04，V-04、SD-01～03 和交接，AC-03。
- [x] T-06 review · 接 T-05，docs/reviews/plan-1403.md 独立复审，AC-04。
- [x] T-07 merge · 接 T-06，终门及 docs/reports/plan-1403.md、归档与清理，AC-05。

## 9. 复审记录

stage: new · PLAN-1403 r1 · outcome: pass · next: work。S4b 既定分派含实施、验证、收尾，呈现 r1 后按该授权执行。无新范围授权。

### T-01 [✅ 已完成] · Spark · 2026-12-20

主检出 §0～8 语义基面 299f7f08a61b8d99b29f65668350f3be71e1ee18。专树和分支同 §8，已关联，起点 0bedbfe0d3856279cf0c805f3975ce73b42e6a6b，auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9，Cargo.lock SHA-256 2a6e07d0255d7e11b685dd6016a8484f3cd8c5f5517281eccac931aee30c6fd6。Linux aarch64-unknown-linux-gnu，rustc 1.100.1。暂存目录及登记已核，未改其他仓。

V-01 按 §6 命令，等待 OS-100/103 64s 后运行。exit 101，17.90s 含准备 17.85s，测试 0.01s，1 失败、134 过滤。foreign_exec.rs:7591 实 [0,0,0]，应 [11,22,33]。3 字节被当作隐藏首指针和间接实参。首版分类和帧后，cargo test --locked -p ace-foreign-contract --lib aggregate::tests 2/2，67 过滤，2.43s，cargo test --locked -p ace-av-core --lib foreign_exec:: 23/23，112 过滤，13.64s 含执行 0.07s。两者 exit 0。原例及旧断言未改。待完整交叉对照。

### stage: work · r1 · outcome: pass · T-02～05 [✅ 已完成] · AC-01～03

实施树基面见 T-01，分支 plan-1403-dev。T-02 e09ffe6a5、eb914d657 共用目标分类，Native 仅在已开放 x64 ELF 入口验证，额外核 emit.rs 拒绝不同目标。T-03 59e74502e 按签名驱动帧，Linux 对按值声明还绑定递归字段，防同名换布局改变分组。T-04 156a1e35e861cb623ef35c2e94abc2bfeb01367f，T-05 e6cbf61f8750922bd0a56f930e406374fbfbe0f6 仅 SD 与路线、债务。V-01 原例与两种编译器的 Small3 均绿。下一步 T-06。

| 本轮 debug/test，exit 0 | 发现及观察 | 准备/发现/运行/总秒 |
|---|---|---|
| cargo build --locked -p ace-av --example prepare_1403 --example prepare_1398，分别传新目录与 aarch64-unknown-linux-gnu | GCC 13.3、rustc 1.100.1，独立两个消费者、两库、描述与摘要。准备阶段编译 | 38.59 + 0.39 + 0.53，清理随 T-07 |
| cargo test --locked -p ace-av --features test-toolchain --test plan1403_aggregate -- --test-threads=1 --nocapture | 4/4 通过，无排除，含两个外部进程 | 44.44 含发现 / 0.20 / 44.70 |
| cargo test --locked -p ace-native -p ace-av-core -p ace-foreign-contract -p ace-av --features ace-av/test-toolchain --lib --test plan1403_aggregate --test plan1398_dynamic_scalar --no-run --message-format=json-render-diagnostics | 取当轮 executable 逐项 --list / --exact --nocapture。aggregate::tests 2、foreign_lower::aggregate_tests 1、foreign_exec:: 24、plan1403 4、plan1398 7，38/38。未选项不计。每例含启动清理 | 14.07 / 0.017402 / 含发现 0.74 / 14.81 |
| cargo t --list，cargo t ace-foreign-contract auto-bindgen ace-av ace-abi ace-native --select-only，python3 -B scripts/m35_group_audit.py --out P/d1.json | 五组均含 mixed_split_required。前两组有本机整组先例，其余含 MSVC、PE、SDK、av-providers 或运行库，按 1391、1398 的本机范围选定向集成 | 0.35、0.07、6.61，均不计测试 |
| GNU x64 交叉 | X1 配置、制备、runner --no-run 与 readelf，执行 0 | 11.104 夹具、46.366 runner、总 58.16 |

等占用与独立写作重合，首次红前 64s，分类验证前约 45s，制备轮 01:22:26～01:32:09 共 583s。避让 OS-103 Nix、OS-100 ui-desktop 与 X4。后续开始前均重核占用。首次启动交叉后另案曾启动 Notes，未干预。新增用例成本（秒，逐例 test profile，均 ≤10，清理含于进程）如下。

| 模块 | 用例与预期 | 实测 |
|---|---|---|
| ace_foreign_contract::aggregate::tests | nested_classes_and_boundaries 递归和边界、rollback_exhaustion_and_budget 整参回退和超限 | 0.001976、0.001296 |
| ace_native::foreign_lower::aggregate_tests | sysv_parts_memory_and_win64_control 签名、栈和 Win64 控制 | 0.004617 |
| ace_av_core::foreign_exec::linux_scalar::tests | sysv_record_registers_stack_and_result 真实分配、首参和混合回收 | 0.001485 |
| plan1403_aggregate | checked_source 两种 use 与无能力/错类型、checked_table_and_layout_identity 同名换字段和错误实参零调用、sysv_native_object 正确机器与错目标拒绝、typed_consumers 两种独立消费者 | 0.097970、0.019121、0.083571、0.009258 |

### 里程碑双端交接 · M3.5 · auto-lang/1403-m35-linux-ffi-aggregate.md@r1

revision=156a1e35e861cb623ef35c2e94abc2bfeb01367f，采用映射见 T-07。Cargo.lock、auto-down 同 T-01。源码 crates/av/tests/plan1403 五项及 examples/prepare_1403.rs 的 BLAKE3 991636e2233ff348d69278e81e8f28b7ab2fb03d0541907cf8a116fbf4f5ecda。版本、特性、ABI、工具链、夹具或依赖变更须重新制备，不跨机器混件。回退至 0bedbfe0d 标量基线，停用 Linux 按值入口。D-1398-01 仅按 Spark 关闭。S4c 接回调与异步，1402 Windows DLL 归原主办。

- item=1403-win-aggregate，owner=W2 Lang-1400，Windows x64 MSVC 早验和冻结复验，NOT_RUN。使用采用提交，按原 Windows 准备流程跑 cargo t ace-foreign-contract auto-bindgen ace-av ace-abi ace-native，具名核 1306 的 C、Rust、AV、Native 原例，V-01，1398 标量与 1402 后 DLL 回归。核 Win64 1/2/4/8 GP、Small3 间接、16B 隐藏首参、PE 和失败清理。Windows 不跑 Linux 或 WSL。
- item=1403-gnu-aggregate，owner=OS-102 V-09，Aunix x86-64 GNU CLI，NOT_RUN。按 1398 归档 §9 GNU 生成步骤，X1 仍用 Zig 0.17.1，指纹 a605934d470ff7bd857a610c0b740f395f6de2e5f99a6e43b0cab7587f53c6c8，目标 x86_64-linux-gnu.2.42。将其中 prepare_1398 和 plan1398_dynamic_scalar 分别替换为 prepare_1403、plan1403_aggregate。目标 x86_64-unknown-linux-gnu。B/A 接收 runner 与完整夹具目录、外部摘要，核实际主机、系统代际、readelf -hW -lW -dW -VW 和 ldd 解析。解释器 /lib64/ld-linux-x86-64.so.2，最高 GLIBC runner 2.39、C 2.36、Rust 2.34，消费者按 $ORIGIN 找库。用独立 TMPDIR、RUST_MIN_STACK=16777216、AV_AGG_FIXTURES 指向收件目录。runner --list 应有 4 项，runner --test-threads=1 --nocapture 须全过。另核 x64 Native ELF 实链与调用，Spark 仅发对象。任一错件、缺符号、错值须保留失败、恢复前版，不能以对象或制备代签。
- 独立常量按顺序为 bump(10,20,30)→(11,22,33)，rotate→(5.5,-0.5,3)，swapq→((10.5,1),(5,4))，mixed→(4.5,-12)，big→(35,110,18)，pressure→(29,34)。C->Rust 6 和 Rust->C 6 均 exit 0，受检两源均返回 1403，动态表每库 6 次正调、3 次拒绝无调用。

| SHA-256 | Spark | SysV 制备 |
|---|---|---|
| runner | cf40171651a86f9dcf1d7b01c6d6f53bb99e6377f0cb6ff4b5912f6fa2c61dea | 913738103442bb66bdbc7301fd40e196e45ad7f74181b6ee24b5bf0633c1758c |
| fixture.json | d101acc9da494032669d4bea5561246a33eb4fd2449b4594c41237c8eebbeaf3 | 4b7a7c94ca0c2478512daa2a6221ec2bb662053654297a6a09f03f0cbeaaee10 |
| libagg_c.so | cd54525d3ceada089ae56a749f86dbece1a1f28518d243180cdf3c92eac9c5aa | 43b23bbe066cd2e8e9db28709d113e85229372ce7dafcae9cabf5f8d075b0ca0 |
| out/libagg_r.so | 213bd41c2d50fe700038b90f371f42951ad49db50249c993ad535eba24805a1d | c2a0be74e6b3dae8a5ef96ab15cfe9f6c7f6cd0216c4a66b4979557ef82cadc4 |
| out/from_c | 27fc3fb87fc9b41f76b9ec8b6d226407de0da66c35902ea1b265d78c632151fd | 9bf88f74a0e19a3de25796460fe51c18c86edb6c58829dedfd171d9da0b4be4f |
| from_rust | a1ec73ca3bb631347d76ed382b582f1859147561f63620a882111523082a8d46 | 91b066b76f756c4395bbf65ff6752f56a65a9c041b3baa1806cf21a13afcd3b2 |

### stage: review · r1 · T-06 [✅ 已完成] · AC-04

review_scope: final · outcome: pass · next: merge。Codex 同会话暂停实现后独立复核，见[正式复审](../../reviews/plan-1403.md)，复审文档提交 2ea4aaa6c。先接主线 UI-277 a436df10a 和执行记录 05e45fa37，守卫 clean。range-diff 4 个实施提交等价，156a1e35e → 089c7e7c13c3d9d85c64a77d326989b577a87c48，文档 e6cbf61f8 → c7b8af1c3，解路线冲突保留 UI-277。非 docs 零差异。8/8 重放及两端 26 件摘要，独立过期负控按预期 exit 101，合计 0.33s。未代签外端。

### stage: merge · r1 · T-07 · AC-05 · 2026-12-20

主检出 reviewed 1a725e4bd。第二次仅同步计划簿记，前后守卫 clean。range-diff 6/6 等价，089c7e7c1 → 3b576f755d0db0403ebda54ed54e860bea5948e1，c7b8af1c3 → 5ab610bfa，2ea4aaa6c → cbe8d459cc11ccaee592f6cf1e23ec308eab9e6d。冻结前后所有非 docs 以及锁、配置、依赖相同。git merge --ff-only 落地 cbe8d459c。SD-01～03 和复审 SHA-256 前缀 4a60a722e6ad、ffcf5885aaea、8746da273cae、725447c81d7f，逐字节符合。两端采用 cbe8d459c 复建，交接输入与预期同上。未推送。见[交付报告](../../reports/plan-1403.md)。

冻结组与集成在同一专树执行，开始等占用 0s，均 exit 0。下表整命令合计 78.86s（分项四舍五入），实跑去重 233 过。清理含于测试或随 T-07，未另计者不拆分。

| 命令或范围 | 执行与排除 | 准备 / 发现 / 运行 / 合计（秒） |
|---|---|---|
| cargo t ace-foreign-contract auto-bindgen --prepare-only --out P/prepg1，随后 --run-prepared P/prepg1/prepared.json --out P/resultg1 | 两次 nextest，69/69、48/48。prepared_source_state 一致，逐项 event=ok，child_validation 有效，排除、漏跑、错误均 0 | 7.65 含发现 / 0.88（调用 0.312、0.287） / 8.53 |
| cargo test --locked -p ace-av --features test-toolchain --test plan1403_aggregate --test plan1398_dynamic_scalar --no-run --message-format=json | 当轮 executable --list 后逐项 --exact，4+7 过，0 排除 | 8.70 / 0.006518 / 含发现 0.52 / 9.22 |
| ace-av-core --lib --test foreign_resources 同法 | foreign_exec:: 24/24，含 Small3 0.006389s，112 非本模块未选。foreign_resources 11/11 | 14.91 / 0.005260 / 含发现 2.08 / 16.99 |
| ace-av --test p1007_foreign_views 与 ace-abi --lib，--test-threads=1 | 7/7，3/3 | 16.47、2.42 含发现 / 测试 0.10、0.00 / 总 16.61、2.46 |
| ace-native --lib --test spark_object_1390 | 列 57+5，--test-threads=3 --skip closures_incremental::tests::audit1027_utf_02，54+5 过，1 Windows SDK 排除，2 ignore | 22.99 / 0.18 / 1.39 / 24.56 |
| 1385 显式 ELF 审计 | ACE_LINUX_ELF_LINKER 用 rustc sysroot 的 gcc-ld/ld.lld，--lib plan1385_v04_real_linked_elf_audit_and_publish_explicit -- --ignored，另过 1。PLAN1385_LEGACY_STORE 原专项未执行 | 0.12 含发现 / 0.15 / 0.30 |
| 新增 Native 与合同单例复计 | 1+2 通过，不重复计数 | Native 复用产物 0.02，合同准备 0.13、运行 0.04 / 0.19 |

冻结新增用例用工作表序列，合同 0.002269、0.002107，Native 0.003021，AV core 0.001765，集成 0.104534、0.025564、0.086518、0.011685 秒。全部 ≤10s。复用同输入的 X1 交叉制备，Spark runner 摘要未变，重核两端 13+13 和标量 17 件。结果 SHA-256 6da10e3a6b44683b90c9e9629e104be60cc6688c68d22318e1a52610790c8073。辅助核验第一次误要求 discovery_complete 为真，第二次把 results 映射当数组。查 scripts/fixed-tests.py，实际执行模式该字段应为 false，按映射逐项核验成功，原始运行未改。

批量收据 covered_commit=f9486f37，之后历史 1380、1390 已在 1398 交 Windows 主检出调度。1403 非十号且未达成 M3.5 里程碑，未新增触发，不推进收据。Windows/Aunix 实机结果仍待，非本机三组未冒充全组。归档时 6/7，T-07 等实际清理。

### T-07 [✅ 已完成] · outcome: pass · 7/7

归档 86b6f235b939e8af18e2ccab784486f049251d3e。26 处本案相对链接与锚点复核通过，归档前 0.058s、后 0.065s。确认主线包含本案、1391、1398 与 UI-277 路线，未引入远端前端迁移。两仓注册、分支、祖先、干净状态、父链与真实路径、所有者、链接和挂载均核验。Spark 无 Windows pwsh 或 D 盘脚本，按 1391/1398 的 Linux 等价守卫，用 scripts/check-junctions.sh、全深度 find、findmnt 及 /proc 的 cwd/exe/fd/maps 复核。无链接、子挂载或可见占用。受保护用户进程为 systemd、sshd、ssh-agent、sd-pam、sd_espeak-ng-mb。

- /home/zpm/.codex/worktrees/lang-1403/auto-lang 含默认、x64 交叉及固定组构建缓存，39875 文件、17076973410 字节、2.6203s。
- 同组 auto-down 只读 detached，1376 文件、27489546 字节、0.0485s。均以 git worktree remove 清理，已删 plan-1403-dev 和空组。
- /home/zpm/autostack/plan-artifacts/plan-1403 包含 auto-lang 下的 TMPDIR、脚本与日志、arm9、sysv1、scalar、stale、x1、objg1、组准备和执行收据。1079 文件、118325791 字节、0.0372s。全部移除，登记转 deleted，无持有。无额外 target、安装、外部投放或其他输出目录。OS-100、OS-103 登记和工作树保持独立。批量历史触发未变。

## 10. 待澄清事项

暂无新增决策。若需扩展调用合同或放开其他能力，先交维护者确认。W2 与 OS-102 的实跑由对应负责人签收。
