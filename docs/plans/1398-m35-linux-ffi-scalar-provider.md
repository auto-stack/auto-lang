---
plan_id: PLAN-1398
status: executing
feature_name: M3.5 S4a · Linux AV 动态 FFI 的标量、浮点与双向 provider 验证
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-20
plan_revision: 3
supersedes_spec_components: [docs/specs/auto-abi/ffi-capability-gap-audit.md]
new_spec_components: [docs/specs/auto-abi/linux-dynamic-scalar-provider.md]
touched_goals: []
affects: [auto-av, auto-abi, auto-test-case]
current_step: 2
total_steps: 10
---

# [PLAN-1398] M3.5 S4a · Linux AV 动态 FFI 的标量、浮点与双向 provider 验证

## 0. 变更摘要

**r3 · 共享实现只在 Spark 验收。** 交付两种 Linux 分发实现，本机真验 AAPCS64，保留 SysV 分配与制备检查。按[模板](../guides/m35-spark-execution.md#w-handoff)交 [W2](1400-m35-windows-native-abi-acceptance.md) 和 [OS-102](../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) V-09。两端未实跑前不得在规范或下游宣称其 ABI 通过。来源案可以独立归档。

**Spark 主办，OS-102 集中验 x86-64 GNU，W2 负责 Windows。** T-01、02 立即准备，T-03 接 1385 的目标定义，T-05 交 W2 早验。若确实改动 Windows 专属实现或已证明 Win64 回归，先处理相应阻断。交 S4b、S4c Linux 加载与调用边界。

## 1. 目标

1. 在既有受检声明范围内正确执行 Linux AArch64 AAPCS64 及 Linux x86-64 SysV AMD64 的动态标量与浮点调用。Win64 原有调用、静态检查、旧 provider 和诊断保持兼容。
2. 真实覆盖 AV 调入 C、Rust provider 以及 C、Rust 调用方消费另一侧的导出。使用独立的有类型调用作参考。单独的外部互调只能证明夹具和 ABI，必须另有经 Auto 受检入口的真实消费。
3. 保持当前最多 16 个逻辑参数及最多 16 个物理字的既有限制与更严格的逐签名约束。结构体按值、HFA、回调、异步端口、macOS、可变参数和扩槽分开处理。保留已有合法路径及拒绝语义，不能用支持范围外的签名扩大本案结论。

## 2. 架构方案

| 机器 | 责任 | 交接 |
|---|---|---|
| Spark S | 唯一实施树。建立独立 oracle、Linux 目标识别和标量分发，验证 ARM64 动态库，制备 x86-64 专项候选 | 先登记 W2 早验向量，再更新冻结提交。给 OS-102 交 GNU runner 与 provider 的重建入口、清单和预期 |
| Windows W2 | 复核 [1385](archive/1385-m35-ac-native-target-identity.md) 的目标身份，运行 Win64 既有测试、混合参数及错误控制 | W2 按冻结候选记录实际 DLL、工具、输入与输出、组结果。不得运行 Linux 或 WSL 用例 |
| Aunix，OS-102 接收 | x86-64 GNU 独立进程实际装载和调用 | 回传 runner 和 .so 的身份、实际加载路径、逐例终态与退出。不得用 Spark 模拟值顶替 |

实际链路为受检声明 → ForeignSpec/ProviderDescriptor → 受控装载与符号绑定 → ForeignStubTable → 动态参数和返回分类 → 原生调用 → Auto 值或诊断。保持原先对宽标量能力位、布尔、字符和资源的验证。Linux 目标共享参数描述与测试向量，按平台选调用实现。

## 3. 技术栈

Rust、C ABI、Cargo、现有 foreign-contract、AV/AV Core、C 工具链、Rust cdylib、ELF64、Win64 DLL。先查已采用的项目设施和锁文件。优先采用类型严格匹配的已验证调用设施，需新增系统依赖时先证明三个宿主的可构建性、运行时依赖和发行成本。不要把不同原型的函数指针直接当成全整数函数调用。

## 4. 需求分析与背景调查

依据 [M3.5 分派](../design/strategy/v06-m35-delivery-roadmap.md#s4a)、[Design 83 §4](../design/83-spark-native-linux-and-arm64.md#native)、[FFI-4A.1](../design/strategy/ace-ffi-completion-roadmap.md#m35-ffi)、[总览](../specs/overview.md)、[能力台账](../specs/auto-abi/ffi-capability-gap-audit.md) 和[受检源调用](../specs/auto-abi/checked-source-foreign-calls.md)。核对 Windows `e1c64876b4`、Spark `2a482ac02` 与 1385 最终交付的差异后冻结基面。

- [foreign_exec.rs](../../crates/av-core/src/foreign_exec.rs) 的 `is_dynamic_admissible`、`dispatch_dynamic_with_muts_bounded`、`invoke_c_dynamic` 是同一条路径。现有 `words: [u64; 16]` 和 `fp_mask_0_3` 只在 `wlen < 4` 标 FP。该掩码不足以表达 Linux 独立参数寄存器和浮点宽度。先实测首败，不把静态推断写成已复现。
- [foreign_source.rs](../../crates/av/src/foreign_source.rs) 已有 Windows 和非 musl Unix 的 load_library、export_of、free_library、load_provider、load_prepared_c、load_prepared_rust。旧字段 `dll` 同时承载文件名。核 descriptor 实际值及加载前的摘要检查，保留已有有效 .so 名称与生产者。静态 musl 的原拒绝保持，禁止把 GNU 动态验证标成 musl 通过。
- [av.rs](../../crates/av-core/src/av.rs) 从 SlotArg 转为 DynamicArg。[resource.rs](../../crates/foreign-contract/src/resource.rs) 定义签名与物理计数。对照 `run_foreign_chain_primed`、`compile_foreign_program`、`execute_foreign_program` 查明哪些签名可走受检源。仅能以底层签名测试的向量单列，不伪报源级覆盖。
- Win64 已有 `ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char` 与 `dynamic_multiarg_dispatch_handles_zero_two_str_and_stack_spill`。保留旧测试和平台条件。1373/1374 的回调生命周期仅作影响面检查。S4d 的 py、f0_text、parity1093_c 继续走其真实装载入口。

## 5. 详细设计

### 5.1 开工、所有权和阶段交接

S 在 `~/autostack/.wt/lang-1398/auto-lang` 创建 `plan-1398-dev` 及必要兄弟检出。W2 使用 1400 验证树核同版候选，不建第二份 1398 实现。按[指南](../guides/m35-spark-execution.md)登记 Spark 的 plan-1398 材料，OS-102、W2 各自独立登记，使用独立轮次。测试夹具源码与回归代码可入库，生成的库、二进制、日志和回执不得入库。每次交接含完整提交、Cargo.lock 摘要、工具、实际 target、向量版本、期望表摘要、产物摘要、测试计数、失败与重验范围。

1. T-01/02 先做只读调查与原版探针。S 核对 1385 采用提交、目标三元组、外部 C ABI 和能力查询边界。核宿主架构与将要装载的库相符。AV 进程只能动态装载当前进程 ABI，不允许用可选编译目标覆盖运行身份。
2. 1385 若只在 native 定义 `TargetDesc::external_c_abi()`，在已有底层共享层复用事实或建立可验证映射。先核依赖图，不从 av-core 引入上层 native 造成环，不再维护另一套独立能力表。需跨模块调整时与 1390 串行交接目标注册文件。
3. S 主写 AV 动态分发与相关测试。1397 主写制备脚本，本案交最小 GNU 目标清单和重验入口，不能并改其脚本或借用完整套件的成功。1395 若改共享 Cargo.lock 或 AV 测试入口，先约定合入顺序，再在采用版本复验。T-06、T-07 可按同一冻结候选并行。
4. W2 在 Windows 验 Win64。1396 的默认允许集合不自动包含 FFI。OS-102 在集中窗口取 Spark 按冻结提交重建的 GNU 候选，经正式 B/A 收件后于来宾隔离目录实跑，禁止安装到系统库。可在首个新 ABI 样本提前抽验。

### 5.2 先对类型和调用路径建模

- 在 `is_dynamic_admissible` 与构造调用帧之间找出全部标量直返、void、旧扩展表单与隐藏参数。对本案合法的固定标量签名，从语义类型保留顺序、宽度、符号、有无返回和返回类别，分别记录总物理字数与 GP、FP 分配。不能从位模式猜参数类型。校验与调用须共享同一签名视图。
- Win64 保留既有前四个位置规则。Linux SysV AMD64 的整数与浮点参数按 6/8 两类独立容量，AAPCS64 按 8/8。超过单类容量后保留另一类可用位置，并按实际 ABI 放置栈参数，检查调用边界栈对齐。用目标 C 编译器原型调用与反汇编抽查核实。保留 16 字上限，禁止截掉第 17 项。测试第 17 项只能在安全准入阶段构造，不调用不匹配的函数。
- 比较现有类型化分发、项目已有 FFI 机制及最小受约束适配的可行性。先跑第 5 个物理参数是浮点、纯 FP 第 9 项及交错溢出三种失败敏感样本，记录选型、调用约定和限制，再展开合法集合。不要生成指数级全量签名表，不为通过样例硬编码原型。所有 unsafe 入口说明类型、生命周期、地址来源、最大长度及线程约束。
- 不把宽标量降成统一 f64，尤其验证负零与 f32 返回。保持原字符合法性、既有 void 副作用、返回位宽和错误映射。聚合、切片、资源和异步仍走既有路径，核同一分发辅助函数的其他调用点，不能误送入新标量分支。

### 5.3 加载与真实双向验证

1. 分别用目标 C 编译器和 Rust 生成有明确原型的共享库与有类型消费程序。复用现有 descriptor/hash/ABI 合同。加载前核文件来源、摘要、架构、声明、导出绑定与依赖。Linux 动态支路不能隐式寻找同名 Windows 库。未知 provider、错目标、缺符号、错摘要须具名失败且目标函数未被调用。
2. 保证表持有库直到最后一次合法调用和依赖对象释放。验证成功加载、缺第二个符号的部分失败、释放后再装、同名新版本更新。通过现有生命周期或受控测试计数证明无重复释放、旧表不读新函数。禁止对释放后地址做真实调用。
3. 用独立 C 调用 Rust 导出、Rust 调用 C 导出，与 AV 调两份 provider 做交叉验证。各自按真实原型编译，输入和 expected 来自同一独立向量，禁止从被测分发代码反算预期。至少一例走现有受检 Auto 源前门到真实 C provider，Rust 侧核实际可用的受检声明。如广义反向调用涉及 Auto 回调，交 S4c，不能据 C↔Rust 互调声明回调完成。
4. 拟增 `crates/av/tests/plan1398_dynamic_scalar.rs` 及独立 C/Rust 夹具。[crates/av/Cargo.toml](../../crates/av/Cargo.toml) 使用 `autotests = false`，按已有 `p1007_foreign_views` 的格式显式登记同名 `[[test]]` 和文件路径。底层边界用例放 av-core 既有测试模块或独立 target。若 x86-64 采用交叉制备，使用经核定的 GNU 工具与实际 Aunix 库代际，明确装载路径、工具链与 runner 身份。三平台不能共用同一二进制。
5. 最小混合样本按 V-02 的类型顺序传入 `(1, 2.5, 3, 4.25, 5.5, 6, 7.25)`，provider 转成 f64，按参数位置依次乘 1～7 后求和，独立预期为 `146.25`。只把第 5 项改成 6.5 应为 `151.25`，恢复后只把第 7 项改成 8.25 应为 `153.25`。所有值可精确表示。另用逐项位回传核调用，避免把一组求和样本当作完整验证。

### 规范增量

| delta_id | add/modify/retire | target | before/after | rationale | acceptance IDs |
|---|---|---|---|---|---|
| SD-01 | modify | docs/specs/auto-abi/ffi-capability-gap-audit.md | 分列 Win64、Linux SysV 和 AAPCS64 真实通过的标量与未覆盖项 | 保持 4A.2/3 等后续边界 | AC-01～04 |
| SD-02 | add | docs/specs/auto-abi/linux-dynamic-scalar-provider.md | 补受检调用、类型分类、错误阶段、装载和复验合同 | 供 S4b/c 及 M6 复用 | AC-02～05 |

按真实验收更新 FFI 路线 4A.1 与 M3.5 分派，列出 macOS、聚合与回调仍未覆盖。

## 6. 测试设计

全部待执行。先建立修复前可判别的失败或受控变异。用不相等的参数、位权或逐项原始位回传避免交换后求和仍相等。新测试名为拟新增，实际注册后先核发现清单。 V-01～06 的本机部分在 Spark 真验，SysV 执行部分转 OS-102 V-09，Win64 实跑转 1400。复审逐项核移交的测试名、对端产物构建方法、独立预期和待验状态。

| ID | 真实输入与调用 | 独立判据及负例 |
|---|---|---|
| V-01 | 各机目标描述、进程架构、provider 文件和实际装载路径 | W2 另验 PE x64，S 为 AArch64 ELF，Aunix 为 x86-64 ELF。错件、错 SHA、缺符号、缺依赖与静态 musl 边界分别命中预期拒绝，核调用计数 0 |
| V-02 | 空参数、纯整数、纯浮点、交错 `i64,f32,u32,f64,f32,u64,f64`，第 5 位单独改变 | 逐位回传与有类型 C/Rust 参考一致。两轮只改第 5 位及第 7 位，变更可观察，旧四位掩码错误可被抓住 |
| V-03 | 固定标量合法签名内覆盖 GP 6/7、8/9，FP 8/9，16 字及单类溢出后另一类仍在寄存器 | 各平台单测类型分配并以真实跨库调用复核。校验低位碰撞但高位不同、栈参数顺序、未越界。超限签名入调用前拒绝 |
| V-04 | 既有 i32/u32/i64/u64、bool、char、f32/f64、void，正负零、窄值符号及非法 char | 核精确整数、浮点原始位、独立副作用计数和原诊断。选择合同允许的值，不引入新 NaN 语义 |
| V-05 | 受检源→真实 AV→C/Rust 动态入口及 C↔Rust 互调 | shell/模拟值、只测类型化直调、只经静态链接均不可计。错误声明须被现有准入拒绝，不用不匹配的 ABI 真实调用 |
| V-06 | 载入、调用、释放、部分失败、新版本重开，受影响的旧声明/能力反例 | 成功路径真实返回，失败无额外副作用，重开可识别新库，旧对象和句柄按合同释放 |
| V-07 | S 实跑 AAPCS64，形成 SysV 制备记录和两端交接 | 三端实跑、失败、重放与未覆盖分别记账。OS-102 和 W2 复核 V-01～06 各自的目标版本。缺签时对应 ABI 不可采用 |

在主办专树核固定入口和依赖。第一段为现有静态入口。第二段在 T-05 完成测试注册后执行。新测试使用本案目录下经核的本机 provider，参数传递在 T-02 固定进测试帮助，不得运行零用例即签收。

```bash
set -euo pipefail
cargo tree --locked -p ace-av-core -e features
python3 -B scripts/fixed-tests.py ace-av ace-abi --select-only
cargo test --locked -p ace-av-core --lib -- --list
```

```bash
cargo test --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar -- --list
cargo test --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar -- --test-threads=1 --nocapture
```

S 在本机以 `cargo test --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar --target x86_64-unknown-linux-gnu --no-run --message-format=json` 指定同一个包和测试 target 制备，取唯一测试可执行文件和匹配的夹具。OS-102 在来宾运行前比对独立摘要与依赖，直接从材料目录执行该二进制，记录 `--list` 和完整输出。Windows 的 W2 先核具名 Win64 回归，再在合适窗口运行受影响固定组。涉及 AV 时核 `cargo t ace-av`，涉及 ABI 合同或消费者时加 `ace-abi`。Spark 按 D1 复核平台适用性，已知 Windows 专属项交 W2 验，混合组逐项登记。共享语义扩大时补实际下游。禁止在 Windows 启动 Linux 用例。

## 7. 验收标准

| ID | 阶段 | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01 单一目标事实、加载及拒绝边界可复现，Win64 兼容 |
| AC-02 | work | V-02～04 在 Spark 动态实跑，SysV 的位置分配、ELF 和制备输入可核。交 OS-102 完整动态向量，Win64 交 W2。目标实际通过由两端签收 |
| AC-03 | work | V-05 三种消费方向及 Auto 受检链路分别具名，未支持范围明确 |
| AC-04 | work | V-06、07 回收、错误阶段和共享回归可追，平台缺口不计通过 |
| AC-05 | review | 独立复查类型和 unsafe 前提、装载到返回、首败与反例，核 SD 和范围 |
| AC-06 | merge | 冻结 Spark 受影响并集，W2 和 OS-102 登记、文档、材料与 S4b/c 交接齐备。已证实回归已处理 |

## 8. 执行步骤

- [x] T-01 · work · S 读 §4 三处生产路径，S 记录 W2 要核的 Win64 对照。列目标、参数、返回、生命周期与旧测试，记录 1385 是否已采用。V-01、07，AC-01。
- [x] T-02 · work · S 接 T-01，可先于 1385。先造 C/Rust 参考、位权向量及安全边界负控，将旧入口交 W2。记录旧实现可区分的样本和失败阶段。V-02～05，AC-02、03。
- [ ] T-03 · work · S 接 T-02 和 1385 采用版本。核依赖方向，补目标选择、provider 身份和装载前拒绝，保留 fixture 与产品边界。V-01、06，AC-01。
- [ ] T-04 · work · S 接 T-03，在 av-core 完成类型与返回分类和调用，复查同步路径及共享调用点，先过混合、溢出与符号位测试。V-02～04，AC-02。
- [ ] T-05 · work · S 接 T-04，按 §5.3 注册真实受检链路与双向夹具，验部分失败、关停和二次载入。V-05、06，AC-03、04。
- [ ] T-06 · work · S 接 T-05，在 Spark 实跑并制备 Aunix 候选，核 AAPCS64 真调用、SysV 独立分配表、测试目标和库摘要，后者仅计制备。V-01～07，AC-01～04。
- [ ] T-07 · work · S 接 T-05，与 T-06 并行向 OS-102 交 V-01～07 清单和逐例预期，登记 W2 的 DLL、混合参数、返回值、降级边界、回收及受影响组，标明早验和重验条件。V-01～07，AC-01～04。
- [ ] T-08 · work · S 接 T-06、07，复查组缺口和最小反例，交 S4b/c 分类、分发接口、支持矩阵及重验条件。SysV 真实调用未通过前限制该目标采用。V-07，AC-04。
- [ ] T-09 · review · 独立复审 T-01～08、V-01～07，复算一个混合向量和一个错误装载，检查没有调用错误原型、无新增告警和范围漂移。AC-05。
- [ ] T-10 · merge · 接复审通过，核最终采用版本、Spark 受影响并集及两端交接，沉淀 SD、路线与归档，按守卫核本案材料与实施树清理。AC-06。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1398 r1 · outcome: pass · next: work（T-01、T-02）。用户确认 S4a，基线 Design 83 §4 与 FFI-4A.1。已核现有源码和检查入口，未运行产品用例。每项按 §8 在此登记真实候选、命令、首败、复验与未验项。

2026-12-19 · stage: new · PLAN-1398 r2 · outcome: pass · next: work（按 §8 首个未完成项继续）。用户批准集中验收。Win64 混合参数、DLL 和 ABI 属提前验证范围，W2 可从首个样本实测。T-07 核移交。S 必须分别通过 AAPCS64 和 SysV，不能代签 Win64。 此修订取代旧记录中等待普通 Windows 回执的条件，原有实测、首败和回执请求保留，不代勾任何步骤。合入前在此记录来源提交、影响面、检查名、目标、独立预期、回退及接收计划 [W2 · 1400](1400-m35-windows-native-abi-acceptance.md)。

2026-12-19 · stage: new · PLAN-1398 r3 · outcome: pass · next: work / T-01。按用户批准的 M3.5 路线 r16 修订。AAPCS64 实跑和 x64 可重建输入归 Spark，Win64 归 W2，SysV 实际验收交 OS-102 V-09。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### work · r3 · T-01 · V-01/07 · AC-01

2026-12-19 在主线 6fa63e219dfdfcbc88a9a9011cb82c95f01eddeb 开工，用户分派专树 ~/.codex/worktrees/lang-1398/auto-lang，plan-1398-dev，同组 auto-down 48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9，材料 plan-artifacts/plan-1398/auto-lang 已登记。Cargo.lock SHA-256 f5eecabe5c8764389f3123f00075d90bfb179ea9ad05818eb841aaf3ba2024c1。DMI NVIDIA_DGX_Spark，Ubuntu 24.04.3 aarch64，Rust 1.100.1。已含 1385 d17883873、59dc7469a，复用 TargetDesc 的 triple、external_c_abi、elf_machine 作开发依赖对照。相对 e1c64876b4 与 2a482ac02，AV 新增静态跨目标准备、对象校验和异步生命周期修复（前者另有 1383 测试差），动态 mask 没变。Native 发射归 1391。

锁定 cargo tree --locked -p ace-av-core -e features 及 python3 -B scripts/fixed-tests.py ace-av ace-abi --select-only exit 0。core 仅依赖下层合同，锁内无 libffi。cargo test --locked -p ace-av-core --lib -- --list 冷建含发现 17.365s，134 项，9 个原警告。W2 早验在原生 Windows 复跑 foreign_exec::tests::{ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char,dynamic_multiarg_dispatch_handles_zero_two_str_and_stack_spill}，核 1303/1304 及后续 V-01～06，保留 Win64 四位置和原诊断。OS-102 V-09 仅收 GNU x64。未签收。

run_foreign_chain_primed 经 load_provider、compile_foreign_program、execute_foreign_program，SlotArg → DynamicArg，lookup 核资源哈希和准入。16 逻辑项，View 双字、out、异步追加 3 字等另受 16 物理字限制。同步返回 GP/F32/F64/Void，异步提交只收 GP。C 成功路径原无 lease，Rust 持有至表及关联工作释放。原 Linux 只承认 x64，Rust 导入、C 头、manual.target/callconv 与进程须共同校验；不动静态 load_provider_for_native。

### T-02 · V-02～05 · AC-02/03 · W2 早验

2026-12-20 实施树 2e5757029。新 target 需要显式准备，用现有 --features test-toolchain 隔离，避免普通 --tests 在没有 provider 时误跑或自动编译。cargo build --locked -p ace-av --example prepare_1398（dev 冷 37.093s，UI-277 PID 3255489 占用累计等约 135s），target/debug/examples/prepare_1398 <新目录> aarch64-unknown-linux-gnu（0.439s）。fixture.json 562c1128415032f6d0addbf4c9851267bddb13092955c1bcee7d9624ebca4827。独立 out/from_c 及 from_rust 各 exit 0（0.002/0.001s），146.25/151.25/153.25，FP9=285，16 字=1496，FP 满后 GP=506，7 项原始位一致。objdump -d out/from_c 在 bl r_mix_v1 前见 x0/s0/w1/d1/s2/x2/d3，栈减 0x90。首败 cargo test --locked -p ace-av-core --lib ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char 为 10375000578.75，期望 9294967312.75（101，0.119s）。AV_SCALAR_FIXTURES 指准备目录，§6 加上述 feature，发现 5（冷编和发现 65.064s），执行 0.179s 仅 typed_consumers 通过，余 4 首败 foreign.manifest，原 C 头仅收 x86_64-unknown-linux-gnu，未过门不推断原 AV 数值。W2 用 MSVC x64 开发环境改目标为 x86_64-pc-windows-msvc，取同源 .exe/.dll，按 T-01 及此向量核 Win64，最终版本见 T-07。

## 10. 待澄清事项

若 1385 未交目标合同，继续原版调查，不并写目标模型。若新依赖超出当前发行或构建合同，S 交选型、兼容性、回退与目标实验证据给维护者后定案。若需扩展源语言签名、聚合或回调语义，先明确独立影响和批准范围。
