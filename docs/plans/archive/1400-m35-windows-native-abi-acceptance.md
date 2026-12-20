---
plan_id: PLAN-1400
status: archived
feature_name: M3.5 W2 · Native、Win64 ABI、PE/COFF、DLL 与缓存兼容验收
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-21
plan_revision: 3
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-abi, auto-av]
current_step: 9
total_steps: 9
---

# [PLAN-1400] M3.5 W2 · Native、Win64 ABI、PE/COFF、DLL 与缓存兼容验收

## 0. 变更摘要

**Windows 主办，可提前验高风险样本。** 1385 已有候选时可做 T-01、02，1398 交第一个稳定向量即可做 T-04。无需等待所有 Spark 案归档。必须在里程碑冻结版本上复核差额。发现影响在途交付的真实缺陷时立即登记到责任仓，普通未回执不拦 Linux 开发。

**M3.5-W 分工。** 本案只签 Native、FFI、DLL、目标缓存与运行库。按 1401 T-03 的同一批仓库提交、锁与输入领取，按来源键保留覆盖关系，共用组只计一次。准备与其他两组并行，冻结后在 Windows 本地集中补差，除高风险样本外无需逐案取件。目标故障在本端定位，公共故障交 Spark。修复换版后重验受影响项。独立于 OS-102，不能以 Weston、KVM 或来宾结果代签。

## 1. 目标

验证 ARM64 目标接入后旧 Win64 调用、可执行物、动态库装载和缓存仍满足原承诺。复核实际 Windows 程序与其消费者。给 W4 交覆盖到具体源、组、产物和目标的结果。

## 2. 架构方案

| 输入 | Windows 责任 | 分界 |
|---|---|---|
| [1385](1385-m35-ac-native-target-identity.md)、[1390](1390-m35-ac-aarch64-object-emission.md)、[1391](1391-m35-ac-aarch64-startup-and-elf.md) | 目标选择、原 Win64 ISA、PE/COFF、缓存、链接、双流与退出 | ARM64 对象和 Linux ELF 由原案在 Linux 验，W2 不运行对应测试 |
| [1398](1398-m35-linux-ffi-scalar-provider.md) 和后续 S4b/c | Win64 标量、浮点、DLL 准入、运行与回收，按触面加聚合、回调和异步 | S4a 不承担 S4b/c 尚未交付的承诺。后续有交付须追加检查 |
| [1395](../../design/strategy/v06-m35-delivery-roadmap.md#d3)、D4 和共享运行时 | 原生驱动、Host/Bridge、外部工具、PE 和 ABI 消费点 | W1 验可移植语义，W2 只核受影响的原生和集成路径。M7 认证单独保留 |

## 3. 技术栈

Windows AMD64、MSVC、Rust、Cargo 固定组、Cranelift、独立 C/Rust 夹具、现有 Native 驱动和 PE/COFF 检查工具。对测试所用编译器、链接器、库和运行环境逐一核版本。测试动态库只用受信来源和本案隔离副本。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../../roadmap-v0.6.md#v06-m35)、[Design 83](../../design/83-spark-native-linux-and-arm64.md#windows-acceptance)、[本期分派](../../design/strategy/v06-m35-delivery-roadmap.md#w2) 和[交接指南 §9](../../guides/m35-spark-execution.md#w-handoff)。2026-12-19 用户批准 W 线，Spark 对已交付的 Linux 范围独立归档。以各仓已采用版本、交接记录和实际消费者确定本案范围。

- 读取 [Win64 既有 ABI](../../specs/auto-abi/windows-x64-v01.md)、[FFI 能力](../../specs/auto-abi/ffi-capability-gap-audit.md)、[Native 缓存](../../specs/auto-ac/mir-native-cache.md)。核 `crates/native/src/mn_target.rs`、`emit.rs`、`cache.rs` 和 `crates/av/src/foreign_source.rs`、`crates/av-core/src/foreign_exec.rs` 在采用版本中的实际路径。
- 1385 交接中的 `TargetDesc` 目标、外部 ABI、能力、缓存键三轴与拒绝顺序是首批样本。原有日志包含磁盘空间导致的中断，未执行部分不能直接计成功。D-1385-01 涉及特定 COFF 未初始化数据节，先核最终采用版本及是否落入本次实际消费范围。
- 1398 的 AV 调用从 descriptor、库摘要、符号解析经 `dispatch_dynamic_with_muts_bounded` 到原生函数与返回判定。已有测试 `ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char` 与 `dynamic_multiarg_dispatch_handles_zero_two_str_and_stack_spill` 可做原版对照。

## 5. 详细设计

### 5.1 开工与记录

Windows x64 MSVC 主办。先在主检出核本案修订与在用树，在 `D:/autostack/.wt/lang-1400/auto-lang` 使用唯一 `plan-1400-dev` 分支。冻结候选只读验证，跨仓按同组真实检出、锁定提交和批准的依赖根解析，不能以链接替代。开工登记 `D:/autostack/plan-artifacts/plan-1400/auto-lang/<round>/`。下文 `$P` 是该轮已登记的绝对目录，每次执行用新子目录。原始结果、变异副本、截图和日志不得入库。每次变更后在主检出 §9 留必要摘要、命令、可重建输入与下一步，不能仅留将被清理的路径。

### 5.2 早验与正式候选

先按 Git 差异登记 Native、FFI、共享锁、运行时、加载与缓存的实际消费者。早验只核触及的风险面，结果记录当时完整提交。任一目标约定、工具、夹具、映射或可执行件改变时交 W4 标过期，按消费者重验。早验发现已证实的兼容性回归，记录最小输入、实际和预期、原有效版本及停止采用条件。正式判定不得混用不同候选。

### 5.3 真实路径和故障控制

1. 从目标选择入口开始，跟踪旧参数、显式 Win64 目标、外部 C ABI、实际 ISA 和链接器。对同源声明做一次 PE 生成和本机启动，核进程真实映像、机器类型、程序输出、stderr、退出码、运行时依赖。保留旧参数和显式参数的业务等价。不能只看 MZ 或编译完成。
2. 对本机缓存做冷建 A、重开 A、修改输入 B、还原 A。独立核命中或失效、产物来源和实际执行结果。错 target、ABI、运行时标签和结构错误均使用 Windows 宿主已有的静态拒绝入口。错架构测试只用不可执行的元数据或静态夹具，不生成或运行 Linux 程序。仅改变外层摘要的失败不能证明深层校验，另做外层自洽但内部目标不符的副本。
3. 使用与 1398 同一输入的 Win64 DLL 和实际 provider 入口。分别验证 AV 调用 C 与 Rust provider、有类型 C/Rust 对照、参数位置、位宽、符号、返回和资源释放。使用合法固定原型。错误原型只验证安全拒绝，不通过实际错误调用试探。确认 DLL 和依赖来自本案输出，缺符号、坏摘要、缺件不能落到 PATH 的同名产物。
4. 涉及原生 AAC 时查原 Windows 准备命令、工具摘要和预制来源。跟踪真实 Host、Bridge、Gen1 消费，核协议、失败归类与恢复，不能用普通 AV 通过替代 PE 路径。若无影响则列调用图、输入和 W1 覆盖依据。
5. 结果按独立测试与真实产品分列，交 W1、W3 实际消费边界。如触发 Windows 专属修复，由原责任人在其实施树完成。修复冻结后重跑原反例、合法邻例和改动影响到的组。

### 规范增量

本案验证现有承诺，原不改产品、公开接口或既有规范。2026-12-20 用户裁定在案内增设修复阶段（T-07），只修本案实测首红且属本仓 Windows 路径的缺陷；不改公开接口、ABI 或冻结预算。本期检查和判定写入 §9，复审核实无合同变化时 SD 为空。若发现产品问题，保留失败并交责任仓处理，修复按采用版本回验。归档只更新 W 路线的结论、证据位置和未签边界。

## 6. 测试设计

以下为拟执行检查。示例使用 PowerShell 7。先核位置、采用版本与工具，失败保留退出码和首个差异，不执行来自清单的任意命令。Windows 不运行 Linux/WSL。

先核入口、空间与工具。按本轮实际触面确定固定组，下方命令展示预检及 Windows 的 Win64 具名用例。只在对应源码已采用的版本执行。验证 Win64 用例已真实发现和运行，单测不能代替完整职责组。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
git status --short
git rev-parse HEAD
rustc -vV
Get-Command link.exe,cl.exe
Get-PSDrive -Name D
python -B scripts/fixed-tests.py ace-native case-ac-language-parity ace-av ace-abi --select-only
cargo test --locked -p ace-av-core --lib ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char -- --test-threads=1
```

示例按原入口核 Native。先审选择清单，混合组保持项目平台过滤，若仍有 Linux 目标项，按 Windows 固定组规则具名排除。需要 AV/ABI、AC 语言或原生 AAC 时先核同版工具与 W1 是否已执行，确认责任后按本仓命令分组执行。禁止把 Linux 固定组或 WSL 加入 Windows 门禁。

```powershell
cargo t ace-native --prepare-only --out "$P/native-prep"
if ($LASTEXITCODE -ne 0) { throw 'native preparation failed' }
cargo t ace-native --run-prepared "$P/native-prep/prepared.json" --out "$P/native"
if ($LASTEXITCODE -ne 0) { throw 'inspect native results' }
Get-FileHash -Algorithm SHA256 -LiteralPath "$P/native/results.json"
```

1398 测试注册后核其 Windows 适用项。若目标含 Linux 用例，先只读枚举，实际用具名 Windows 入口。W2 不能把这些测试经 D6 未获准的组运行。

| ID | 输入与执行 | 独立预期或反控 |
|---|---|---|
| V-01 | Win64 原目标和显式选择 | 核生产端→COFF→PE→真实进程。检测目标被宿主或旧缓存错误覆盖。错配置在消费前拒绝 |
| V-02 | 缓存 A→B→A | 原件可重新启动，单轴变化使坏副本不可用，恢复后再次真实读取。记录首次失败与重建 |
| V-03 | 链接与原生运行 | 核正常程序、错误出口、双流、失败后保旧。按原约定验输出与退出，保留异常分类 |
| V-04 | 混合参数和浮点 | 按 1398 的七参数向量核 146.25、151.25、153.25，另验第 4/5 槽、栈传参、负零位、整数高位、void 副作用与 16 字边界 |
| V-05 | DLL 身份与生命周期 | 错摘要、缺导出、重新装载和合法重试。核错误时未调用、成功时实际库、句柄释放和新版本结果。后续聚合/回调按已交合同扩展 |
| V-06 | 原生消费者及冻结差额 | 追踪 Win64 AAC 或其他受影响调用方。旧版输入不符拒绝复用，适用组和错误案例在新候选重验 |

### 集中验收交接

仅核 1413-W 的 MSVC 工具、/STACK、链接和 ABI 影响。复用 W1 同版结果，有差异再复测，不重复计数。Windows 专项不回压 Spark。

| 移交键 | 来源 | 验证范围（按上文分工执行） |
|---|---|---|
| 1413-W | [PLAN-1413 · 后端](../1413-m35-spark-a2r-app-backend-stdlib.md) | 在 Windows/MSVC 按 1413 V-04 复跑四组及受影响增量，逐例核 66 个 MSVC、/STACK:268435456、32 个 Node 依赖、worker 空 stderr 与 HTTP 截止。W1 主测，W2 核工具、链接和 ABI 差异，保留首败与重放。 |

记录来源提交、工具和包、系统/架构、预期、实际、失败重放及负责人。移交时状态为待核，已有同版证据核实后可复用。原始分母、排除依据和未执行项单列。缺件、零执行、其他架构通过均不能抵扣。

## 7. 验收标准

| ID | 阶段 | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01、02 Win64 目标、缓存及恢复正确。 |
| AC-02 | work | V-03 真实 PE 与原生运行时可用，受影响拒绝和失败保旧成立。 |
| AC-03 | work | V-04、05 Win64 调用、加载、生命周期和已交扩展有独立参考，不能由 Linux 成绩代签。 |
| AC-04 | work | V-06 责任组与真实消费者完整，首败闭合并交 W4。核 §6 集中验收交接项及其适用范围。 |
| AC-05 | review | 独立复审全部工作条件，核原件、覆盖、反控、失败与重放，排除同数换项、假通过及过期证据。 |
| AC-07 | work | 修复阶段：本案首红中的 Windows 缺陷在本案专树修复，原反例在原失败环境重放通过，有新增回归，受影响固定组在修复后版本通过；不属于产品缺陷或需改合同的首红给出定位依据并具名移交，不得放宽断言或加大预算。
| AC-06 | merge | 冻结采用版本的必要并集已验，结论和未覆盖边界已交 [W4 · 1401](../1401-m35-windows-milestone-signoff.md)，复核变更及回退依据，完成归档和本案清理。 |

**集中验收通过条件**　上述本案适用项逐项有可复算的同版通过证据或明确范围裁定。首败需具名修复和重验。独立复审确认无漏项后方可归档或签收。

## 8. 执行步骤

- [x] T-01 · work · 独立读取 1385、1390/91、1398 及后续计划，分配 W1/W2 的 AAC 责任，核首批可复用证据。V-01、06，AC-01、04。
- [x] T-02 · work · 接 T-01，核 Win64 旧入口、目标身份及缓存 A/B/A，先做高风险早验。V-01、02，AC-01。
- [x] T-03 · work · 接 T-02，对采用版本实跑 PE、双流、错误与恢复。V-03，AC-02。
- [x] T-04 · work · 接 T-01 和首个 FFI 样本，可与 T-02/03 的准备并行。核 Win64 真 DLL、位权、原生对照及负控。V-04、05，AC-03。
- [x] T-05 · work · 接 T-03、04，按接口实际采用补原生 AAC、资源回收与跨模块消费者，核 W1 已有结果的适用性。V-05、06，AC-03、04。
- [x] T-06 · work · 接 T-05 及 W4 冻结身份，重验失效证据与修复，交 W4 分项结论及回退。V-01～06，AC-04。 同时交 M3.5-W 的来源键、复用依据和未闭项。同步核本案集中验收交接项。
- [x] T-07 · work · 修复阶段（2026-12-20 用户裁定增设）。D-1400-08：`source_publication::atomic_replace` 的长路径原子替换。D-1400-09：t16 首红定位。修复后在专树重跑 ace-abi 及消费该库的 ace-av、ace-native、ace-aac-syntax 与语义集。AC-07。
- [x] T-08 · review · 接所有 work 项。独立复核 AC-01～04、V-01～06，抽查一次真实原始结果和一项变异拒绝，核来源、遗漏、警告及规范影响。记录提交和结论。AC-05。
- [x] T-09 · merge · 接独立复审通过。核冻结后差额并重跑受影响项，写 §9、更新路线和归档链接，登记接收范围。按本仓守卫核本案材料与工作树清理，未闭项不得冒签。AC-06。

**批量回归另计。** 本案编号为 10 的倍数，实际交付时按仓规核对 `.last-batch-regression.json` 的 `covered_commit` 和当期里程碑批次。需要补跑时由主检出负责人预约单实例 `cargo t all`，避开其他 Agent 的批量窗口，按 Windows 范围核子项终态，交 W4 引用。立项和分项早验不触发全量。

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-19 · stage: new · PLAN-1400 r1 · outcome: pass · next: work（T-01）。用户已批准 M3.5 Windows 集中验收，依据 Design 83 §1.1.1 与联合路线 r13。只做过立项静态核查，所有平台实跑与签收均待执行。

登记来源键、工具、库与 PE 来源、实际进程、用例和参考、首次失败、重验、排除与旧件恢复。1385 的历史记录和后续提交须分别核实。

2026-12-19 · stage: new · PLAN-1400 r2 · outcome: pass · next: work / T-01。按用户批准的 M3.5 路线 r16 修订。本期 Windows 迁移案内分工负责 Native、FFI、DLL、目标缓存与运行库。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### 2026-12-19 · work · r2 · Windows 早验

T-01 · 唯一专树见 §5.1，`plan-1400-dev`，材料轮 `r01`，早验基面 `9b8f5026f500e4327281b604b7217e746f0b25af`，同组 auto-down `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`，W4 最终候选待定。用户指定 Windows，避开 1397。按 `git diff --numstat 81f8488cfb9e3cddad6c5a102ee9f9d73e3ddcd7 9b8f5026f5 -- crates Cargo.* .cargo scripts/fixed-tests.py scripts/test-groups.toml` 核 1385 落地后这些路径仅组表新增 portable-frontend 11 行。g10/g11 为旧证据，保留磁盘中断及后续重放。D-1385-01 的 .bss 仍单列，A09 当前标量路径不覆盖，console 不缓存。1390 在途，1391、1398 草案，未见相应实现落主，S4b/c、D4 到件再增验。预查点可先验旧 Win64，不能代签后续增量。

与 1399 T-01 分工确认。W2 接 1395 原生 ace-aac-syntax 1046/1047、适用 CT、ace-aac-host、ace-aac-bridge、ace-aac-gen1 1053 和 case-aac-gen1-language-parity。原生预制按同版 lexer、grammar 与工具重新制备，核实际 PE、manifest、调用及 SKIPPED。W1 只执行 D3 可移植三组及路径反控。共同 AV 用例保留一个执行身份。1398 七参双 provider 与缺件、坏摘要、符号拒绝和释放等到同源向量交付再对照，旧函数指针单测单列。本轮不触发交付批量回归。

#### T-02 准备 · 增量 02

W4 新增 `1397-W2-Native`，现领 19 键。专树从 9b8f5026f5 干净快进至 `404d6124870a343399e8bc5dfc566ee03f53f789`。承接 [W4 的历史首红与同预制重放](../1401-m35-windows-milestone-signoff.md)，不将 556 个 Native 旧通过项算作本次执行。Git 核实 `load_provider_for_native` 扩展 GNU 编译条件，Windows 既有判据保留。新 SysV、.a 及目标检查只在 Linux AC 制备入口，Windows 不执行该腿。复核原 Win64 的产物、缓存与 DLL 仍需真实证据。

MSVC 工具目录 14.44.35207，cl 19.44.35222.0，link 14.44.35222.0，项目链接器 rust-lld。Cargo.lock、组表 SHA-256 前缀 f5eecabe5c876438、2f9da79214a3ce06。以 `python -B scripts/fixed-tests.py <组> --select-only` 分别核 Native、case-ac-language-parity、ace-av、ace-abi 以及接收的 5 个 AAC 组，共 9 项，0.713s。case 两项为 Case runner，其余 nextest。静态筛选不算执行。含跨目标发射的混合样本不在 Windows 运行。

W4 增量 03 已接收第 20 键。6a85db0f00 的 ace-source-ast 与锁发生变化。保留 404d612487 作为旧版早验点，正式冻结时重核受检声明到 COFF、PE 和真实输出，不以 1397 旧版组替代。等待 W1 先用本机窗口，Win64 具名执行、ABA 重开与深层错件尚未计入结果。

**交接 · work · 1/8，下一步 T-02。** 与 W1 共用同一 Windows 测试位，21:46:35 仍有 musk-055 校验和 Rust 子进程，占用时间见 1399，不重复统计。当前专树 `404d612487`。本轮仅完成选组和源码核对。材料区 `r01/win64.rs` 为未编译的临时验证源码，拟以 MnDriver::with_store 分次重开，main 返回 42/42/43/42，第二和第四次 forbid_codegen。核发射与命中、机器码、PE 真实退出、元数据单轴拒绝及重算外层摘要后的错机器类型，另接 §6 双流、陷阱及保旧。未启动产品构建或测试，不以早期收据代签，未保留后台进程。

#### T-02、03 · Win64 实跑及恢复

2026-12-19 · stage: work · r2 · 专树与组内依赖均干净，早验提交 `404d6124870a343399e8bc5dfc566ee03f53f789`，auto-down 同 T-01。22:30:25 W1 补充验证结束后才启动 W2。等 W1 的首次调度超时返回 89，未启动产品。CIM 复查全机活跃进程和本树租约，22:30:29 空闲后首次预编译，因本次设置 CARGO_INCREMENTAL=1 与本机 sccache 冲突，0.0937513s exit 101，尚未编译用例。只将本次命令的该变量改为 0，原锁原组重试。采用 MSVC Rust 1.98.0、test profile 与 §9 原工具，临时目录均在本轮 r01。

`cargo test --locked --offline -p ace-native -p ace-av-core -p ace-abi -p ace-av --lib --test conformance --no-run --message-format=json-render-diagnostics` exit 0，联合准备 122.7460406s。按 Cargo JSON 的 target.src_path、profile.test 与 executable 取本次二进制。逐项先 `--list`，再以相同过滤串 `--test-threads=1 --nocapture`，核逐键终态、内部跳过及 stderr。下表的“未选”仅是 libtest 的 filtered out，不计排除或通过。单次调用含启动和内部清理，未另测清理。预制和专项集成单列，不计固定组全量成绩。

| 标签与实际目标 | 选择范围 | 发现 / 通过 / 未选 | 发现耗时 | 执行耗时 |
|---|---|---|---|---|
| coff · ace-native lib | plan1385_v01_windows_unit_lane_still_round_trips_its_product | 1 / 1 / 51 | 0.1441528s | 0.0817130s |
| pe · ace-native conformance | cache_tier::mir_native_ 10 项、transaction_tier 的 link_failure 和 publish_io_failure 两项、console_lane 的 exact 与 trap、pio01/04、elf03_windows_twin_real_pe | 17 / 17 / 273 | 0.1543699s | 4.5705208s |
| ffi · ace-av-core lib | ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char、dynamic_multiarg_dispatch_handles_zero_two_str_and_stack_spill、rejections_happen_before_dispatch_with_callee_count_zero | 3 / 3 / 141 | 0.0582980s | 0.0115649s |
| abi · ace-abi conformance | ffi_1a_multiarg_1303、ffi_1b_wide_scalars_1304，含实际 DLL 构建、C 原生 PE 对照与 Rust 入口 | 4 / 4 / 335 | 0.1342560s | 1.5875140s |
| av1125 · ace-av conformance | c_provider_1125，真实 C strlen、来源与权限反控 | 8 / 8 / 2332 | 0.1573573s | 0.0876857s |

五次发现共 0.648434s，运行 6.3389984s，33/33，0 ignored、0 失败、0 内部跳过。按 `标签/全测试名` 升序每项 LF，SHA-256 `bcd87cfc128ff20f70046033a76f135a86b88983cf077e5e669d9212e854d58a`。仅运行 Windows PE 孪生例，不运行 Linux 目标、WSL 或性能套件。旧版 core、av、av-core、source-query、lowering、a2x、native、abi 和 conformance 的既有告警保留。未新增仓内用例。

**V-01、02。** 以同次 JSON 中的 rlib、linked_paths、`rustc --edition=2021 -L dependency=target/debug/deps -C linker=rust-lld.exe -C link-arg=/STACK:33554432` 构建外置 `win64-v2.rs`，0.754721s，运行 0.9093947s，均 exit 0。旧 MnOsTarget 与显式解析 x86_64-pc-windows-msvc 的 TargetDesc 对应 ISA 均为 WindowsFastcall，外部 ABI win64，非 PIC、opt None，错误 triple 拒绝。MnDriver 的原入口没有独立 --target 参数。用显式描述映射的链接入口对同一 COFF 和入口包装再链接，实跑退出 42。两路核 PE32+ AMD64、仅 KERNEL32.dll!ExitProcess、空双流。

同一项目、同一存储每轮重建驱动，main 依次返回 42、42、43、42。发射 / COFF 命中 / source memo 命中依次 100、011、100、011，第二、四次禁发射。每轮链接和执行各一次，另起进程直接启动原路径同值。PE 2048 B，COFF 190 B，A、B 的 BLAKE3 前缀 5fe3eb1dd7219472、fe1856cd6e76d22d。清单指纹、链接收据、工具和系统库身份、单元 ID 与内容逐项核符，A 原件 ID 恢复。改 ABI、target、runtime 分别键未命中且按 ID 读取命中对应拒绝。单独把 COFF 机器字段换为 0xaa64 或 0，再入独立库重算外层摘要，均在 coff 拒绝，原件仍可读。

**V-03。** UTF-8 和 NUL 双流、陷阱前输出与退出 70、PE 孪生例退出 7、导入反控和发布 I/O 回滚通过。另在显式链接目录以 100 个 0x58 作为无效目标文件，确认 rust-lld 报错，已有 PE 与 .mn-link.txt 逐字节不变，未留 .tmp-，再次启动仍退出 42。上述结论关闭本版 T-02、03，未涉及 D-1385-01 的 .bss。

#### T-04 · 七参、16 字与 DLL 装卸，部分未通过

`ACE_AV_C_PROVIDER_DIR` 指向本树 crates/foreign-contract/c/parity1093_c。复制并核实本次 `target/debug/prepare-av-providers.exe`，在 r01/providers 制备，14.6431333s exit 0。按描述符重算 parity1093_c 和 f0_text 的 DLL SHA-256 为 `21cc6118139cfb9a58ef2365b1f37c1e056673bb3630c6b044cd5bade42b13d9`、`e1108b39a7009a1ef904b2eea6cc4a500d3dd95b091882f4c010f50310a6b594`。核 Rust stamp 与 lib。附带生成的 Python 适配器未计执行。

外置专项均由同版本 Rust 依赖与本机工具执行。以下为每次进程外层实测秒数，含内部设置与销毁。构建 DLL 的场景仅作显式集成测试。每一行内的顺序和返回码对应原记录，正常退出 0，断言失败 101。所有探针单次均 ≤10s。

| 输入与检查 | 构建 | 实测与结果 |
|---|---|---|
| win64-v2 · 上述目标、缓存、保旧 | 0.754721 | 0.9093947 通过 |
| weighted-v2 · C / Rust 有类型调用、AV 动态与 Auto 源 | 0.7569347 | 0.3826305 / 0.3035470 均通过，显式库持有者退出后卸载 |
| 同一七参库经描述符再装，Rust / C | 复用 | 0.0531371 通过 / 0.0732945 退出 101，C 返回值正确但仍映射 |
| wide16 · C / Rust 各 8 个整数与 8 个浮点交替 | 0.7864285 | 0.3817465 / 0.3058470 均通过 |
| lease · 原版 Rust / C，UTF-8、NUL 和两轮装卸 | 0.4605766 | 0.0473821 通过 / 0.0144399 退出 101，C 未卸载 |
| lease · 缺描述符 C/Rust、错摘要 C/Rust、缺导出 C、缺 DLL Rust/C | 复用 | 0.0052488 / 0.0054150 / 0.0059125 / 0.0063497 / 0.0075552 / 0.0062743 / 0.0103514，末项分类断言 101，其余通过 |
| PATH 前置合法同名件，按上行后五项重放 | 复用 | 0.0112982 / 0.0077052 / 0.0104653 / 0.0072879 / 0.0303507，诊断逐字不变，末项仍 101 |
| reload · 缺第二个导出、Rust 更新、C 更新、C 跨进程更新、AV worker 重试 | 0.6342801 | 0.0946643 / 0.0258300 通过。0.0228771 / 0.0271954 / 0.0612560 退出 101，分别为 C 两版文件占用和缺件分类 |

另制备两份测试专用新版本，仅将同一接口返回值加 10。C 的制备 0.7306042s，Rust 的制备工具构建 0.5555981s、制备 0.3187076s，仅导出第一项的对照 DLL 构建 0.0856584s。三者均只写 r01。

**V-04。** 参照 1304 的合法原型，取 1398 规定的 (i64, f32, u32, f64, f32, u64, f64)，按位置乘 1～7 之和。基准 (1, 2.5, 3, 4.25, 5.5, 6, 7.25)，第 5 位加一、复原、第 7 位加一、仅第 4 位加一。两库的固定原型实调与动态返回位逐项相符，依次 146.25、151.25、146.25、153.25、150.25。核实际映像路径，Auto 源检查、MIR、ABC、AV 实跑均返回 1398，混合与比较共 10 次。分别经现有 `load_provider` 再验同一声明与输出。16 字实调用 i64、f64 交替取 1～16，同法加权为 1496，末位改 17 为 1512，均经 Auto 真源。仅第 15 位加 2^32 的固定原型与动态调用为 64424510936。17 个整数、16 个参数含一个双字视图仅验静态拒绝。负零、宽整数、void 和非法字符见原版 1304 与 ffi。此为本地同向量早验，待 1398 正式交样后再核来源与差额。

**V-05。** 错摘要、缺首符号、仅缺第二个符号 c1304_f64_eq_int 均在调用前拒绝。后者已解析第一符号，返回 foreign.load，确认库已卸载。原版两库非法 UTF-8 被拒且 callee_count=0，随后合法 `a\0b` 分别返回 1 与 3。用不增引用的 GetModuleHandleW、GetModuleFileNameW 核实际路径及最后一张表退出后的映射。发现两项阻断，见 [债务台账](../KNOWN-DEBT-AND-RISKS.md)。

1. **D-1400-01**。Rust 映射序列 0/1/0/1/0，原路径可写，同进程 3→13。C 为 0/1/1/1/1。原件和七参件都在销毁表后残留。非截断写打开返回 Windows 32，停止同进程更新。退出后在同一专用副本路径换版，新进程得到 11，销毁后仍占用。成功路径 `load_prepared_c` 没有 Rust 所用的 pin_code_image。禁止以进程退出代替库释放。
2. **D-1400-02**。保留 C 描述符但只缺 DLL 时，直接入口与 `language_source_worker::serve` 都给 admit / foreign.artifact，无运行值。[规范](../../specs/auto-av/language-parity.md) 要求 foreign.prepared。worker 同进程换合法闭包重试 `c_strlen("hello")` 返回 5。PATH 中已有同名件仍拒绝，未发生误加载。

**交接 · work · r2 · 3/8。** 上述 33 项之外另执行 26 次进程探针，19 次通过、7 次断言失败，归并为两个问题。26 次共 2.8174563s。48 条计时命令合计 152.3713231s，含首次准备失败，不含进程间核对、人工间隔与等候。W2 资源复查与等待共 156.198s，含 musk-056 的 27.952、21.812 和 83.408s，W1 等待另计。逐键与探针复核 0.006s。按 times.txt 中唯一标签升序依次拼 .log 和 .err 原字节（native-prep 取重试）SHA-256 `7e268d4a2f2cdbb9421b5759dd4e331d5c5c680133665f9e9e8bc7b4bb5b8460`。无工作树代码修改，材料在途保留。至主线 `3943fb3a0b`，foreign_source.rs、foreign_exec.rs、rust_provider.rs 和上述规范内容一致，未将代码比对记作新版实跑。T-04 保持开放，交 AV 加载器负责人、1398 及 W4。修复后在实际采用版重放原反例、邻例和受影响组，再接 T-05 原生 AAC。冻结、复审与交付批量回归尚未执行。

#### T-04 复验 · PLAN-1402 r1

2026-12-19～20。用户要求先修复 D-1400-01、02 并复验，后续继续本案 Windows 验收。原 r01 的首红全部保留。取 1402 专树 `765ce704cb445ae6848b6c6dde1838ee4471b040`（含 018 T-01 基面 `1e0e60c76b`），auto-down 仍为 48cd962fbd。AV 装载器将 C 库绑定到调用表的代码引用，四个 AV 与 Native 分支在实际读取时区分缺库和坏件。无规范变更。

对应 V-04、05 的 25 个实测探针全部通过，包含 7 个旧失败。使用同一批原源码和输入，替换绝对材料根后用同提交依赖重建。两库七参、16 字、超限签名的静态拒绝、缺少第二个导出时的部分绑定清理均成立。销毁最后一张表后 C 库不再映射，文件可写，原进程原路径更新返回 1→11，另进程再装返回 11，Rust 返回 3→13。直接装载、普通 worker 和 Native 均把缺 C DLL 判为 foreign.prepared，坏摘要仍为 foreign.artifact。worker 同进程恢复后得 5，PATH 有同名件也不替代。

原 1125 八项及新回归两项 10/10，完整 ace-av Windows 实测 2621/2621，另 34 项原过滤、5 项 Linux 相关混合例裁定排除、1 项原忽略。AV、AC 同版 1093 消费共 10/10。上述为 1402 的同轮结果，W2 不重复计量。W2 专树干净快进至该修复提交，重建本版原生 AAC 预制，独立使用 r02。1398 仍待正式交付，所列为 Windows 本地早验，未签后到能力。

#### T-05 准备 · 018 T-02 后的原生 AAC

2026-12-20。主线采用 ab2b3d5e3e 后，1402 两笔修复换基等价。1400 先核无独立代码或修改，专树同步至 `42d9989bf5d18860cd925e145032f2940b64798d`，同组 auto-down 仍为 48cd962fbd。23:58:07～00:35:52 等 018、057 和其他编译，含静态准备约 2265s。新基面下只使用本次 r02 材料。

- `cargo t ace-aac-syntax ace-aac-host ace-aac-bridge ace-aac-gen1 case-aac-gen1-language-parity --select-only` 2.9595301s。用 `cargo build --locked --offline --profile runtime-dev --target x86_64-pc-windows-msvc` 构建 ace-collections-runtime 与 ace-text-runtime，1.9444512s。以同树 target 中的 ace_collections_runtime.lib / ac_text_runtime.lib 为库，prepare-debug。debug 工具 ace-aac-bridge、prepare-gen1、gen1-worker、prepare-av-providers 63.6756565s。另以 `aac-ct-bootstrap,aac-foreign-semantics` 构建 prepare-native 与 prepare-semantic-foreign 35.6768076s。复制已核预制器至 r02/providers，同树 C 工程制备 9.1888555s，C、Rust DLL 摘要前缀 011e7be9ab0c6730 / 19ff002ba5dcebc3。
- `prepare-gen1 <gen1>` 128.0456863s，driver、compile、tools、scalar-trap 四个 manifest 及两个 AAC PE、Bridge、worker、typed-entry 库齐全，无 SKIPPED。driver.manifest SHA-256 为 99b501c514b4a306ecac10370dc2300a30a65f8fc32c3d902f1b69217f91991d。`prepare-native <syntax>` 和 `prepare-native <sem> semantic` 14.0107702s、63.8808831s，以上均 exit 0。
- `prepare-native <ct> ct` 1.1663467s exit 1，app::client 缺 app.paged，见 [D-1400-03](../KNOWN-DEBT-AND-RISKS.md)。四个功能开关用例 aac1055_ct_executes_literal_arguments_and_lazy_bool_through_bridge、aac1055_ct_resource_failure_has_no_value_and_recovers、aac1048_ct_executes_instanced_generic_closure_through_bridge、aac1048_ct_constant_change_recomputes_no_stale_freeze 未执行，不计通过。其余语义用例按原 aac-foreign-semantics 入口分列。

#### 2026-12-20 · 接 W4 增量 04

保留原 20 键，新增 1390-W2 三组及 018 的原生消费一键，共 24 键。详见 [1401](../1401-m35-windows-milestone-signoff.md)。[1390](1390-m35-ac-aarch64-object-emission.md) 已归档，主线 WindowsFastcall 改由 ISA 默认约定导出，须核真 PE 和 SDK。018 T-04 改动 auto-source.at，AAC 语法驱动将其计入摘要，Gen1 boot_oracle 同样嵌入，前版不能直接复用。完整 ace-native、case-ac-language-parity 和受影响 ace-av 含准备阶段归冻结门。

#### T-04 复验与 T-05 交接 · 2026-12-20

收到 W4 增量 05 的 25 键。018 T-06 的默认前端已切换。1402 在 `955a68163aece34bddb9bebea03b6171d542bc0d` 复验通过，原 7 红均已闭合。定向 10/10，探针 25/25，ace-av 2621/2621，AV、AC 两端 1093 共 10/10，详情见 1402 §9，同轮不重复计量。上轮材料留存。

08:20 接收 [1414](1414-aac-ct-driver-paged-sync.md) 关闭 D-1400-03 的交付。1402 等价换基至 `022a363820c6b4bf659f6e595091fe7a1ab4e5cc`，无其他实现差异。1400 干净同步至该提交，auto-down 未变。使用 r03 重制原生 AAC、CT 和 hosted，再核 Windows 目标、缓存与 SDK。用户允许两路低并发，超时需空闲复验。

#### 022a363820 · r03 原生 AAC 制备

08:20:14 起，W1 正在另树制备 ace-source，按用户授权低并发并行。使用同树 target，CARGO_BUILD_JOBS=2、NEXTEST_TEST_THREADS=2、CARGO_INCREMENTAL=0，清空当前子进程编译包装。所有制备均 exit 0，清理含在调用内。关闭 1402 的前置等待门后才执行。

| 与 r02 相同的入口或补充步骤 | 外层耗时（秒） |
|---|---:|
| 五组 --select-only | 0.8322909 |
| runtime-dev x86_64-pc-windows-msvc 两库 | 2.5833463 |
| Gen1、Bridge、AV 工具 | 147.7156692 |
| syntax 含 aac-ct-bootstrap,aac-foreign-semantics | 48.1389416 |
| prepare-av-providers | 32.8993313 |
| cargo build -p ace-native --bin runtime-warm 及实跑 | 62.0334331 / 2.7176122 |
| prepare-gen1 | 181.3020279 |
| prepare-native 的 1046、1047、1055 ct | 18.898553 / 76.9311391 / 3.465934 |
| ace-aac-bridge --example prepare_foreign 构建、制备 F0 及独立的 prepare-semantic-foreign | 2.7691718 / 0.5447709 / 0.8453313 |

核 C、Rust DLL 摘要 42108f5d952fb4e5、bd30385d2df620e4。collections、sched、typed 运行库已制备。Gen1 的编译器、执行程序、Bridge、worker 以及 1046、1047、1055 驱动与 collections 副本全部为 PE32+ AMD64。Gen1 Bridge 与 worker 对应同树工具摘要相同。Gen1 driver.manifest SHA-256 为 `c8708660315e0379d9312c927887e124846374367fe2fda23ddc5d8fd4867441`。1055 driver.manifest 为 `ae27f240d7831761668b749fddb64b0e48316255d8a8f34942e41afe65bfdbbd`，首行指纹 `095e68bfea319515523a6f65cceb37e321e5a2631ad8206a81c797d79bd7a321` 与 1414 一致，覆盖此前缺 app.paged 的原制备失败。PE 与清单核验 0.260345s。

#### r03 · 固定组与真实 Gen1 消费

`cargo t ace-aac-syntax ace-aac-host ace-aac-bridge ace-aac-gen1 --prepare-only --debug-tools --out <aacpre>` 550.2871086s exit 0。相同组 --run-prepared 指向本轮 prepared.json，50.8413905s exit 1。驱动 50.037s，按固定组工具拆为下列四次调用。未改测试和并发预算。各组发现键、实际终态与子项校验相符，0 漏执行。清理含在调用内。

| 组 | 实际通过 / 执行 | 原排除 | 发现 / 运行（秒） | 首轮退出 |
|---|---|---|---|---|
| ace-aac-syntax | 37 / 53 | 0 | 0.4987932 / 17.7809344 | 100 |
| ace-aac-host | 21 / 22 | 0 | 1.1582512 / 14.8311458 | 100 |
| ace-aac-bridge | 12 / 12 | 0 | 0.4712786 / 1.3363787 | 0 |
| ace-aac-gen1 | 31 / 33 | 1 | 1.2647918 / 12.6027826 | 100 |

首轮 101/120，gate_passed=false。未计 gen-next 的原忽略 compiler_image_must_emit_and_run_the_independent_probe。prepared 和 results SHA-256 分别为 `0517928ab536d35e72c7b08d31e2fd91a286f844208c714073a5c84e6943c9b4`、`994070895f9f5e721f55a13614ab72ace32e69eea26666a6f5272bb0976c8bc0`。

- 语法 16 红。adjacent_numeric_slice_bounds、corpus_basics / collections / calls / functions / numbers / patterns / types、decode_all_profiles、grammar_data_identity_binding、typed_age_and_scheduler_profile_parity、aac1055_conditional_for、两项 pipe_role 及 explicit_type_arguments 共 15 例涉及语法表、解析输出或 CST。另有条件符号列表返回 MODULE_ERR SYNTAX alpha.at。参见 [D-1400-04、05](../KNOWN-DEBT-AND-RISKS.md)。
- Host v05_host_diag_scenario 3.5307787s 首次两路返回均为 0，预期目录含 D:/… 前缀，实际 Windows 路径用反斜杠，首个工作目录的逐字比较失败。保留第一次失败，用相同临时目录的 Windows 原生拼法隔离重验。
- Gen1 boot 实测 240623602 与期望 116995691 不符。按内嵌语法 466 块与独立编译 463 块即可精确复现，见 D-1400-04。gen1_corpus_sweep_ac_native_probes 首轮 47 份输入、28 个实跑探针、126 个原条件跳过、内容失败 0，内部 11.0637891s 超过原 10s 限制，nextest 11.0722061s，等空闲重验。Gen1 直接外部库消费 plan1252_t06_foreign_providers_and_controls 1.9852939s 通过，含 Rust 9/0、C 5、能力/错误头名/缺根/坏摘要 7 次请求。此项不抹去同组失败。

独立 `cargo t case-aac-gen1-language-parity` 制备和按原件执行 213.9882307s / 27.0504061s，均 exit 0。发现 3.9344477s、执行 18.6370067s。29/29 唯一 PASS，28 个 gen1、1 个 ac-native。报告中 2727 未选和 348 SKIP 不计通过。Case 驱动内部另有并发子进程，未把外层两路视为子进程上限。results SHA-256 `9ac0594df4baba3bc678db8e15e440a16f6775c37b0cbeb52c18c7c0cd0e6bb4`。离线初核展示误取摘要不含的 detail 字段，改读 case 和 check，复核两个清单、四组逐项终态、Gen1 实际行与身份，0.0171444s。

#### r03 · CT、Bridge 与语义补充

- 测试构建显式使用 --locked --offline，运行单线程。1055 与 1048 两对 CT 例通过。同版 `cargo test -p ace-aac-syntax-conformance --features aac-ct-bootstrap --test semantic_conformance --no-run` 341.6259121s。首次按 aac1048_ct_ 和 aac1055_ct_ 列表 0.5668501s，额外匹配 read_set_projection_is_static_and_names_constants，筛选守卫暂停执行。该静态检查已在下列语义组通过。以同一 libtest 二进制 semantic_conformance-dc85989107a53652 单列 r02 的四个全名，--exact 发现 0.0108253s，执行 2.9217298s，4/4，另 83 未选。
- `cargo test -p ace-aac-bridge --test hosted` 的 gen0_native_auto_client_ 两例，准备 1.9131752s、发现 0.5806732s、执行 3.4560291s，2/2，16 未选。标量请求 943 字节、F0 2134 字节，1.4258123s / 1.4700417s。原处置与授权断言通过。D-1400-03 同版回验完成。
- `cargo nextest` 选择 ace-aac-syntax-conformance 开启 aac-foreign-semantics，.config/nextest-full.toml，--test-threads=1 --no-fail-fast --success-output immediate。list 含构建 4.362106s，run 179.0575549s（内层 177.823s，exit 100）。逐键 187/193，0 skipped。semantic_conformance 83/83，aac1050_bridge 1/2，aac1050_mir 102/103，semantic_foreign 1/5。失败分别为文本请求缺能力、借用文本被拒的诊断码不符和四个合法声明进入 HIR 后仍要求旧类型报告。均未走 DLL 装载，详见 [D-1400-06、07](../KNOWN-DEBT-AND-RISKS.md)。sem-run.err SHA-256 `57ea0636196e565bf8a9dad8b59569a898cd1fae1c875aa541104cf045d82c1a`。
- 另用 AAC1046_CASE=parse、A2X_RT_BUDGET=536870912、原 1046 驱动核 D-1400-05。输入依次为组合、仅条件导入、仅 pub spec fn x() int、pub spec X {}、普通函数。aac 模式 0.2621582 / 0.1838945 / 0.1325222 / 0.1304237 / 0.1406234s，组合与单独 spec fn 分别在 84..100 和 3..19 报 malformed spec-item。packages-ct 为 0.1076387 / 0.092216 / 0.0322555 / 0.0297885 / 0.0396381s，仅命名 spec 报 trailing unparsed tokens。只作定位，不取代原例。

#### r03 · Win64 与 DLL 交接

按 T-02 联合构建，153.0589089s，先列后跑，以下均 exit 0。内部无跳过。探针临时源码只保留于本案材料。

| 同 r01 入口 | 通过 / 实跑 / 未选 | 发现 / 执行（秒） |
|---|---|---|
| coff 加 audit1027_utf_02 SDK | 2 / 2 / 50 | 0.1459667 / 2.3696117 |
| pe | 17 / 17 / 273 | 0.1359883 / 6.1311745 |
| ffi | 3 / 3 / 141 | 0.0834449 / 0.0159993 |
| abi | 4 / 4 / 335 | 0.1521726 / 1.8754395 |
| av1125 含 1402 两例 | 10 / 10 / 2332 | 0.1749961 / 0.116122 |

合计 36/36，发现 0.6925686s，运行 10.508347s，按 r01 方法键集摘要 `2a23f15b05bcac5dc81c5c67807a14811958619cc7541a7c34528d4f2d28962f`。这 10 项属于本版单验，不与 1402 的 AV 组叠加。r03 的 times.txt 计时合计 2124.9089946s，含首红和重新选取 CT，未含额外诊断及空闲重放。整批脚本末尾因 AAC 固定组、CT 选择和补充语义失败 exit 1，CT 后续精确重验已单列。

win64-v3 以 T-02 的 rustc 入口重建 1.0007748s、运行 1.3088511s。旧与显式 x86_64-pc-windows-msvc 均为 WindowsFastcall、win64。SDK、PE 导入审计、保旧恢复与双流同 r01。冷建、重开、改动、恢复依次 42/42/43/42，两轮命中，A 原件 ID 恢复。另将实测 PE 放入 COFF 槽，或保留 8664、把首节重定位表指针设到对象末尾且记录数为 1。重算外层后独立存储重开，分别以 MZ/PE 格式错误和重定位表越界拒绝，原件仍可读，0.0209101s / 0.0225162s。probe.log SHA-256 `8ad938075dd296117def1fce53bcf644d5d236339a30db5758889a8cfbbdfa87`。

用 r03 的 gen1-worker 与 mn-worker case-run 发送相同 C 程序 `c_strlen("hello")`，显式声明合法能力。每条路径保持正确的 .lib 和描述符及 PATH 同名件，分别只缺库、注入错误字节、恢复原件。Gen1 以 gen1.foreign 下的 foreign.prepared、foreign.artifact 拒绝，恢复真 PE 返回 5，各耗时 0.038959 / 0.0277876 / 0.3864053s。MN 前两次 exit 1，直接报上述对应码，恢复 exit 0、链接和运行各一次，程序返回 5，0.1285368 / 0.0070869 / 1.4931172s。6/6，合计 2.1411044s。按相对路径排序拼接六个 response.json 原字节摘要 `3221096706a97460b5f5b62bfc8fe5a27c6e8c4196faa8e74b2f76c80a116979`。独立复核恢复映像与原件同源。

**T-04 本地样本通过，4/8。** D-1400-01、02 由 [1402](1402-av-prepared-c-dll-lifetime.md) 合入 bf6b2fee0b，非文档内容与 022a363820 一致。未给 1398 后续实际交付、S4b/c 或完整里程碑签收。T-05 保留 AAC 失败。合入后的 1390 具名检查通过，完整组在冻结后补差。

#### r03 · 空闲重放与交接 · 2026-12-20

08:56:07 起等 1399 的 ace-abi 与 059 的校验。最初的调度脚本转义错误，PowerShell 在解析期拒绝，未执行产品。修正后连续两次全机进程与本树租约空闲，09:01:40 启动，等候 332.7006257s。沿用 022a363820 的四组归档、输入和约束。通过 fixed-tests.py 的 execution_lease、verify_prepared（0.3190114s）、plan_from_manifest 和 run_rust，按原表达式追加精确名称，required_tests 核名单，NEXTEST_TEST_THREADS=1。仅 Host 将 TEMP、TMP、TMPDIR 与 AUTO_PLAN_ARTIFACTS 改为同目录 Resolve-Path 返回的反斜杠绝对路径。

| 原件单项 | 发现 / 运行命令（秒） | 用例（秒） | 归因 |
|---|---|---|---|
| gen1_corpus_sweep_ac_native_probes | 1.83784 / 10.7018253 | 9.5883484 | 原 10s 门通过。首红保留。命令含归档解包 |
| v05_host_diag_scenario | 0.9014482 / 3.307325 | 2.4120486 | 同目录标准路径通过，首次环境差异 |
| gen1_boot_native_matches_independent_reference | 1.0795595 / 1.3248055 | 0.243844 | 仍为 240623602 与 116995691 不符 |
| 1046 语法身份与条件列表 | 0.4877058 / 0.7587787 | 0.0462943 / 0.2237748 | 仍为嵌入表不符和 MODULE_ERR SYNTAX alpha.at |

这次复验共 20.7892537s，子项收据均有效，5 项中 2 通过、3 复现。四个 result.json 按相对路径排序拼原字节 SHA-256 为 `9c4033b4ad212e38968a82912c0476afa3ad8788b2310f09de4dc4954e697804`。首轮四组总门仍为失败，按原键去重复核后 103 项有通过证据，17 项未过（Syntax 16、Gen1 boot 1）。另有语义专项 6 项未过。合计 **23 项未通过，已知超时项全部完成空闲复验**。无 1402 相关失败，未签 W2 整体。后续按 D-1400-04～07 交 AAC、前端与 Bridge 负责人，修复后从同版重新制备，回归原失败及受影响范围。W4 领取 1402 释放/缺件和 1414 CT/Hosted 的修复差额，不改其他任务维护的 delta05。

#### 2026-12-20 · r04 · T-05 接收修复候选

已核 022a363820 至 350d496cc1 非文档差异为空，干净的专树由前者同步到 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955`，依赖 48cd962fbd 未变。D-1400-04～07 的首败键集 SHA-256 `1a5c167c12be4b7f410a87a08312d3dfe208d46a0dc90a4e37914d2ee5ece649`。按原二进制、名称和断言复验，**23/23 通过**，另有 3 项新增通过。原始终态分别见 PLAN-1415 §9 的逐名记录。完整组及实际消费另核。

1400 已登记 r04，Windows x64、MSVC、同树 target。1415 负责原生 AAC 和语义实跑，1400 单独使用低优先级、编译 1、测试 1 复核 Native 和 AC。依 W4 增量 06 的 33 个 W2 键审查，W1 摘要两键由同版 auto-test-cases 提供交叉核实。1400 的 cargo t ace-native case-ac-language-parity ace-adapters --select-only 0.5596647s，exit 0。

#### r04 · Win64 原生与 AC 语言消费者

- `cargo t ace-native --prepare-only --debug-tools --out "$P/native-prep"` 970.5922691s，exit 0，归档 453.958768s。旧版命名检查见 r03。以 r04 的 win-native.py 在 execution_lease 下调用 fixed-tests.py 的 verify_prepared、plan_from_manifest、enumerate_rust、execute_plan。保留原配置和 `::performance::` 排除，额外列出原归档名单 4.647613s，556 个可运行、2 个原忽略。从 crates/native/src/mn_target_plan1385_tests.rs 提取该提交第 165、270、323、450、483、547、634、696、805、851、920、1066、1218 行的 13 个完整名称，排除 Linux 目标生成、准入与 ISA 选择。保留 88、225、339 行的 Windows 常量、目标往返与错误请求。Linux 腿/WSL 归专用环境，不计通过。将剩余完整名称交 required_tests，核对实际发现及逐例终态。
- Windows 适用集 **543/543**，原忽略 2 项是 legacy_store_artifact 与 real_linked_elf 专项。nextest 汇总 35 skipped 含平台、性能和原忽略。发现 4.56902s，运行命令 284.29683s，内部 279.664s，整个脚本 294.4448013s，exit 0。SDK audit1027_utf_02、A09 Windows 与 elf03_windows_twin_real_pe 分别 2.08708、0.07590、0.27410s。子校验有效，最高并行 1，未运行和错误表均空。完整名按序逐行 LF SHA-256 `1e4462d3c04a5fb3cc02e556d2b182207b52ec5a7b0f962d022c6681275ebd44`，prepared.json 为 `99d589754ed78838f5b28f977b7fbbf06ec4bbce7227381d0ef8fd5a43296df6`，results.json 为 `9456a592f1e09512cc0c1bc2e7951a858e1c59997aa8baf43461aedc624e9622`。
- `cargo t case-ac-language-parity` 以 --prepare-only、--run-prepared 同一 case-pre/prepared.json 执行，命令 63.2403998s / 98.4536533s，均 exit 0。发现 3.585565s、执行 86.392509s。3104 个检查中原 SKIP 348（AC 117），其他视图 NOT_RUN 2120。实际 **636/636**，language 627、scalar 9，每个 execution_key 对照 suite、case_file、source、oracle 摘要，0.041328s。排序逐行 LF SHA-256 `bce8c23c5035372ee3a9cfca3b62c20b10584d103d91da01ac03979b778af76a`，prepared.json 为 `063ef5dc6da75fb42f3b142db1c1689c40947713477e0f271dbb592c8b9a809c`，results.json 为 `8bddb80ebdf68cab0cf20b6fea6e37105dded3b9ed00bd067013b09059d8ed97`。均含进程清理，无单独计时。

#### r04 · T-05 交接

1415 实施 `bcaa0f266170dcbf9db6c824adb86a6dcd8f9955` 已由独立复审并快进至 master，完整运行见 [1415 §9](1415-aac-windows-grammar-and-contract-parity.md)。固定九组 1806 个唯一通过，另 2 个原忽略。原生四组原 120 键加三项新增，56/56、22/22、12/12、33/33。Gen1 corpus 9.576084s，保留原限制。语言 Gen1 29/29，CT 4/4、Hosted 2/2，语义原 193/193。Gen1 与 MN 的受控 DLL 仍为 6/6，缺件与错件均不得回退至 PATH，恢复均实跑得 5。D-1400-04～07 已闭。上方 AC 636 项中有 470 个成功结果和 166 个预期诊断。

`cargo test --locked --offline -p auto-test-cases --lib ac_gen1::tests::missing_float_runtime_link_is_a_named_gap_not_an_adapter_error -- --exact --test-threads=1` 单验 1/1，176 过滤，首次编译及发现 39.1724717s、运行 0.5908722s，exit 0。先前 win-ac.ps1 整体 exit 1 源于 W1 补核 auto-test-cases 的六个旧身份失败，[D-1399-01](../KNOWN-DEBT-AND-RISKS.md) 保留，不能将 1399 的 33 项全移植到本版。旧版 W1 的 2619 个 AV 结果也未覆盖 1402 的两个新正例。同版 AV 另核。

**T-05 早验完成，5/8。** 1391、1398 仍为 drafting，首轮 Windows 早验不能代其交件。D-1385-01 的非生产缓存边界仍单列。T-06 接 W4 冻结身份，复核最终采用的共享输入、加载及实际 ABI 消费差额，异常时撤回该版消费者并以原件核对。

#### r04 · AV 与资源回收

冻结实施 `bcaa0f2661`。按 `cargo t ace-av --select-only`、`--prepare-only --debug-tools` 和 `python -B "$P/win-av.py"`，0.2151949/237.8383943/480.9948841s，均 exit 0。同上原生组的 fixed-tests.py 入口，调用 17 项工具，按 [1402 §9](1402-av-prepared-c-dll-lifetime.md) 的精确五项排除。2661 个声明，34 个正式性能过滤，5 个 Linux 等跨目标混合例归专机，另 1 个原忽略 publish_1147::pub_1147_race_helper。平台预查 2.733822s、发现 2.69067s、运行含清理 474.57961s，内部 471.777s，最高并行 2。原始 started 比实跑多 1，逐名确认该项终态为 ignored。其余与 selected、终态、results 完全一致，child_validation.valid 和总门均真。**2621/2621**。同法核上方 Native 全集 578，性能过滤 20、目标排除 13、原忽略 2、实跑 543。

- 1402 的最后释放和缺库/摘要/恢复各 0.060534s、0.060497s。async_wait_cancel_flag_survives_cancel_until_late_completion 0.007934s、async_wait_submit_rejection_releases_registry_and_port_once 0.008271s。四项均在组内。
- 排序后的实跑键逐行 LF SHA-256 `8c4b7126e40c439405e8271207a5b7020dfa22c18f995671c4461b497b01eea5`，prepared.json 为 `00e44cd02c8c22089380c291c631d85ca27eac0346f611745dc05ef1dd424780`，results.json 为 `d95a08c5af4fd29c9dd162a163d650bf0a9a2e6c6c6773a3bd22db55f70a517d`。交 W1、W4 共用，不与 1399 的旧版或 1402 的历史实跑重复计数。

#### r04 · 目标、缓存与已知边界复验

复核基于 `bcaa0f2661`。用 cargo test --locked --offline -p ace-native --lib --tests --no-run --message-format=json-render-diagnostics 取同次唯一 rlib 和 native 路径，407.5041309s，exit 0。按 r03 相同库选择用 rustc --edition=2021 -C linker=rust-lld.exe -C link-arg=/STACK:33554432 重建逐字相同的 win64-v3.rs（SHA-256 `fea1528f718af731386e80f9e62a5282dd9b1c8c8257e895a80b599e4234ba64`）。构建 0.8775278s，执行 1.1217859s，均 exit 0。每轮新开驱动并实际执行。默认和显式 Win64 均 WindowsFastcall、win64，冷建/重开/改变/恢复为 42/42/43/42，两次命中不再发射，第一、二、四轮 A 的 ID 一致。目标、ABI、运行库及 machine 错件被拒。把 PE 放入 COFF 槽或令重定位表越界，分别 0.0293683/0.0238888s，明确拒绝且原件可读。强制链接失败保留 PE 和收据，重启为 42。probe.log SHA-256 `719133a2e1780d795b4de681fdbdbd0f5c57af46be4db18c9ca8c4da1ac4a88e`。

**D-1385-01 本版复现**。V-03 生产 A09 的语言单元、控制台输出和退出检查均通过。按来源键再单验非生产的 console 单元直接入 A09。沿用 1385 SRC、console_compile、console.stdout 授权、split_units、emit_console_unit_coff，未生成 Linux 目标。第一次探针把 console 配置送到语言发射入口，构建 0.814853s / 执行 0.1823912s，exit 101。第二次试用私有编译入口，编译 exit 1，0.1941185s。第三次 console 走普通指纹被明确拒绝，0.7919059s / 0.1849153s，exit 101。这三次均未到达 A09 还原，不作产品判定。

最后以实际 console 对象的 content_hash 作为隔离缓存样本指纹，CoffMeta::for_unit、put_unit_coff 后关闭 ManagedStore，再 open_existing 和 get_unit_coff_by_id。bss4.rs SHA-256 `8ac45d476adb0550100824440f156c4f55ea2e25a678593bafc5b5b51bee25cc`，同上另传同次 ace_av，0.8702122s / 0.2087814s，exit 0/1。569 字节 AMD64 COFF，.bss 大小 65536、原始指针 0、flags c0100080，写成功，读取报 `Admit("coff", "coff admission: malformed object (section raw-data window overruns the object)")`。对象 SHA-256 `32bfcb9c17245e6a298818df67303773b1f31c5eaed9bcc0469869aff3cff249`。这条额外检查按失败交 W4。当前 console 没有单元缓存消费者，维持原边界；未来采用前按 [D-1385-01](../KNOWN-DEBT-AND-RISKS.md) 补合法节与越界负控。未动生产准入。

W4 增量 06 回交 33 个 W2 早验键，其中 29 个通过、1 个失败、3 个待交，详见 [1401 §9](../1401-m35-windows-milestone-signoff.md)。T-06 仍待冻结。

#### T-06 · 两端同步后的待验项

Spark `05360e4636` 已含 1391、1398 归档版。上文“待交”的三键现待 Win64 复核。另按 Spark 1403～1406、1412 的实际变更核对聚合、回调、运行库、原生 AAC 与 FFI。D-1385-01 交 [1417](1417-win64-coff-uninitialized-section-restore.md)。[W4 编号对照](../1401-m35-windows-milestone-signoff.md)保留历史证据身份。

#### T-06 增量 · 1398 旧证据与合并修复

2026-12-20。r05 在 `05360e4636` 上 cargo t --list、--select-only 为 0.332 / 0.255s。构建 prepare_1398 用 178.520s，调用制备程序 0.817s，exit 101。MSVC 生成 dep.lib 但链接要 dep1398.lib，LNK1181。六项专项未在该次执行，另列旧两例 102.641 / 0.557s，2/2。合并版 `46a5516558` 已按 /Fe:dep1398.dll 修复。原专树执行 git pull --rebase origin master 后快进到 `0f7dfb336c`，同组 auto-down `48cd962fbd`。

r06 在专树执行 `python -B audit206.py`，0.172s，exit 0。工具核对脚本前几次因误把 discovery_complete 当作执行态标志、脚本拼接或变量覆盖未产出有效收据。核对 fixed-tests.py 后按正常执行的 gate_passed、完整发现集、启动与终态、错误与未执行集合逐一检查。合并核验的 4312/4312 六组原件及 1398 原始 6/6 详见 [W4](../1401-m35-windows-milestone-signoff.md)。两旧例 `dynamic_multiarg_dispatch_handles_zero_two_str_and_stack_spill`、`ffi_1b_wide_scalars_win64_fp_gp_neg_zero_void_and_invalid_char` 在合并后的 ace-av 均为 ok。复验来源到本版本无该专项、制备和分派实现差异。

逐一核 34 份夹具的 SHA-256 及 5 个 DLL 的 8664、PE32+ 头。1398 V-04 七参、负零、返回和参数边界，V-05 摘要、缺符号、依赖缺失、Rust 戳、图像共持、末持有者释放和 1398→2398 重载均有实跑终态。混合平台 process_abi_matches_native 按原条件归专机。fixture.json SHA-256 `bbf69cede78576acccd64bb884df85cf671fbb0f57f8ca92d5ac723a0bdca5e4`，test-scalar-final.log `c3ed08f70e36a8de8f97c984d45056e63e5eac8b51121329fa55b6982c817c4c`，check04.json `6e26e688d11162fd102b5f56faf07cbda69d5a02da8482114bee320000e00e37`。以上按既有收据复核，不重复计数。

#### T-06 增量 · 1391-W2-native 的 Windows 同源消费

2026-12-20。沿用 [1417](1417-win64-coff-uninitialized-section-restore.md) r02 的 `7924b8b4709bf0176402393241d6ac9ac2ac3077`、已核 rlib 和制备工具环境。按该案 §9 的 rustc 命令和原库选择器编译外置探针，入口均为 d_main。仅取 `cases/linux_hello.at` 的原始 Auto 源（SHA-256 `b29d31de6b066fec63858623e53343cf9eb66d0353188ad281a55f74cf192721`），从 `spark_elf_1391.rs` 取 STREAMS、helper 和 inc 模板（文件 SHA-256 `102e3c7232602db3ff016568c2c34b4a0b06fbc4310050f9a07c9cb35fc74c60`）。未执行 Linux、ELF 或 WSL。按 MZ、PE 签名、0x8664、PE32+ 和非零入口逐个核对真实 PE，并独立启动观察进程的完整退出码和双流字节。

- 首次 w2pe.rs 对 void main 选了 `console_native_build`，构建 2.650s，执行 0.220s，exit 101。hello 在链接前被 `Unsupported("result", "result type is outside the mn data/owned ABI")` 拒绝。源码 SHA-256 `4888ab3b4860bcde0d1d950d2f7f6e07ee9a6f0b5122808ecb549fe7b04155bd`。复核 `native_console_unit_entry_is_a_named_capability_boundary`、`LowerMode::allows_unit_result` 与[正式语言入口](../../specs/auto-ac/language-native-lane.md)，这是 Win64 console/1 的既定限制，原失败保留。未改源、改 ABI 或放宽断言。
- w2pe2.rs 仅继续首次中断的另外 7 例，1.959 / 6.036s，exit 0。console 按原授权，STREAMS 的 stdout 为 UTF-8 `你好 wörld\n\na\0b\n\n`，stderr 为 `err!\n\n`，退出 42。helper 无双流、退出 42。MnDriver::request 执行 inc(0/256/-2/69/2147483647) 得 1/257/-1/70/70，均无输出。对后两例逐个跑 trap_probe 和 trap_label，依次为 None 与 `mn.trap.add-overflow`。源码与输出 SHA-256 为 `a32f2f654b5af60877f560d94c608caf19dcecafa1895a2d28849489ba9b863e`、`1fc46bf4b201f11ef952dbd037256bce5171a9d45c6b1eb33684fbedc32a832e`。
- language1391.rs 走 MnDriver::ephemeral().request_language，授权 ac.source.language.av/v1、console.stdout、console.stderr，用同一 Hello、STREAMS 和 helper。构建 0.936s、执行 0.885s，exit 0。实测 Hello 的 3072 B PE 退出 0，stdout 精确为 `Hello, world!\n`，stderr 空。另两项复核一致。源码与输出 SHA-256 为 `6da82be19a6b1a6081c06ffe224da967afcd08abf6f4f8d88acdf9e2daec2398` 和 `adca8e3d5f7a04b2e5c89999fe36b5c2bccb59432a147ccab678b52d7403730a`。同源各入口不重复累计。

#### T-06 增量 · 1417 交回

[1417 §9](1417-win64-coff-uninitialized-section-restore.md) 冻结于 `7924b8b470`。原 r04 的 569 B COFF 以相同 SHA、ID、指纹和读取入口重开成功。两入口及十类反控通过，D-1385-01 关闭。Win64-v3 的 42/42/43/42 及旧件恢复通过。Native 545/545 与 AV 2624/2624 各含一项同工具同归档空闲复验，原首败有记录，AC 636/636。audit1027_utf_02、Windows PE 孪生、Console Unit 拒绝和新增聚合对照均过。1391 和 1398 的三个早验缺口已有上述实测依据。T-06 尚待 W4 冻结和增量 08 的 ABI、聚合、回调、运行库与原生 AAC 逐键复核。

**2026-12-20 · 排期核对**　[顺序 1 · Windows](../../design/strategy/v06-m3-m35-execution.md#windows)。W2 按 T-06 核 Win64 ABI、缓存和 DLL。1417 已关闭 D-1385-01，按冻结差额补验。 本次仅更新分工，未新增实测或签收。

#### T-06 增量 · r07 · master 00145dec1b 同版重验与 W2 分项结论

2026-12-20。专树自 `0f7dfb336c` 干净快进至 `00145dec1bd931a6967ed85acac051074b3f1ae3`，auto-down 仍 `48cd962fbd`。自上次 AAC 实跑基面 `bcaa0f2661` 起 Spark 合并改动 native、av、core、foreign-contract 与三个运行库共 106 个文件，故在合并后版本整体重验。`Cargo.lock` 5808a67e99…、组表 2f9da79214a3… 未变，`fixed-tests.py` e5b3d76c64… 已内置 18 项 Windows 目标排除（1421），不再使用自写排除脚本。材料 `D:/autostack/plan-artifacts/plan-1400/auto-lang/r07/`，Windows x64、MSVC 14.44.35207、rustc 1.98.0、同树 target，CARGO_BUILD_JOBS=2、NEXTEST_TEST_THREADS=2。其后 master 新增三笔提交仅改 a2r-std 与文档，不触及 W2 路径。**W4 尚未冻结，以下是冻结前同版分项，不代签 T-06。**

**最终采用的一轮（next-prep4 / next-run4，同一 prepared.json）。** 制备 21.5s，运行命令 884.19s、内部 882.9s。

| 组 | 通过 / 执行 | 原排除 | 运行（秒） |
|---|---|---|---:|
| ace-native | 545 / 545 | 2 原忽略（另 13 个 Linux 目标项由排除表裁定排除） | 167.7 |
| ace-av | 2624 / 2624 | 1 原忽略（另 34 性能、5 跨目标混合例） | 460.8 |
| ace-abi | 453 / 454 | 0 | 196.7 |
| ace-aac-syntax | 56 / 56 | 0 | 19.2 |
| ace-aac-host | 22 / 22 | 0 | 9.8 |
| ace-aac-bridge | 12 / 12 | 0 | 1.0 |
| ace-aac-gen1 | 32 / 33 | 1 原忽略 | 12.5 |
| ace-foreign-contract | 73 / 73 | 0 | 0.5 |
| auto-bindgen | 48 / 48 | 0 | 0.4 |

逐组子校验有效，未执行与错误表除上述两项外为空。case-ac-language-parity 制备 8.11s、执行 110.98s，**636/636**（原 SKIP 348）。case-aac-gen1-language-parity **29/29**（28 gen1、1 ac-native）。prepared.json 为 `b72399d1355ba1824462a869b7a34febbd1af6f103f9e61c7280ffd6e0e02cf4`，results.json 为 `edb02340b8b015cbb317062c8b68294b4d7eb3982bcd76dda9618ec8580d2fbf`，case 与 gen1 的 results.json 分别为 `2bf5007c67f78cf4b0e9f0db4440a9100df9e1be2a941ee80218203800e6ce17`、`e32b4aaaf3cd6afe8c0a1282923eac2aac4cf76a485ac169a444f0756cfd79fc`。

两项首红及处置：

1. `gen1_corpus_sweep_ac_native_probes` 47 份输入、28 个实跑探针，内容失败 0，内部 10.97s 超原 10s 门（r03 同项）。单线程隔离重放通过，命令 45.75s。首红保留，不改限制。
2. `ace-abi::source_foreign::source_foreign_formal_cache_discovery_budget_keeps_pointer_and_repairs_without_production` 在 `foreign.publication.replace` 报路径不存在，三轮复现，**产品缺陷**，见 [D-1400-08](../KNOWN-DEBT-AND-RISKS.md)。将 `AUTO_TEST_SCRATCH_ROOT` 换成 55 字符的 `P:\auto-lang\r07\scratch-a\…`（`subst` 临时盘符，指向本案材料区，已解除）后以同 prepared.json 重跑 ace-abi：**454/454**，201.96s，results.json `84cef89a0beebdfd5ae00800f6e74c68c84a012d701c4331f277fd13574f31c1`。这是绕开缺陷的环境归因，不关闭 D-1400-08。该组在 33 字符根下另有一项 `c_cache_canonical_text_admission_precedes_store_publication_and_repairs` 首红一次（"canonical output was not rejected at its admission boundary"），scratch 根 25、35、45、55、60 字符五档单跑均过，64、66、68、70 四档起前者失败，55 字符根下组内通过；其预算假设同样依赖 scratch 路径长度，并入 D-1400-08 备注。

专项补充（同提交、同工具）：

- plan1398_dynamic_scalar：`prepare_1398` 新目录制备 0.91s exit 0，生成 `dep1398.lib`，无 LNK1181；`--test-threads=1` **7/7**，39.10s，含 `process_abi_matches_native` 在 Windows 实跑。fixture.json `9df65e87861323e3a74f6a1efdc18d301771b121c8109dac173a5c0c5a9d49ec`，日志 `84e4466587f581b0ef4526d215d5d0ed9ac5b14e4194c3f3a82967ca7c3d14a8`。
- 语义集（aac-foreign-semantics，四个测试目标，单线程）192/193，200.15s，仅 `aac1068_t16_text_conversions_round_trip_checked_hir` 首红；单跑通过 3.88s，原因未定，记 [D-1400-09](../KNOWN-DEBT-AND-RISKS.md)。semantic_foreign 5/5、aac1050_bridge 2/2、aac1050_mir 102/103、semantic_conformance 83/83。sem-run.err `07d0881d141c2955fd289f2d344d95d724c3627c6a78bafe8d0d0bacd770a91e`。
- CT `--exact` 4/4（1048 两例、1055 两例），hosted `gen0_native_auto_client_` 2/2（夹具 `ACE_AAC_FOREIGN_FIXTURE=r07/ff0`，由 `prepare_foreign` 制备）。auto-test-cases `missing_float_runtime_link_is_a_named_gap_not_an_adapter_error` 1/1。
- win64-v3 探针（源 SHA-256 `fea1528f…`，按同次 rlib 与 rust-lld 重建）：构建 1.04s、运行 1.13s。默认与显式 x86_64-pc-windows-msvc 均 WindowsFastcall/win64，冷建/重开/改动/恢复 42/42/43/42，命中不再发射，A 原件 ID 恢复，PE32+ AMD64 2048B、仅 `KERNEL32.dll!ExitProcess`。probe.log `b21fdb79ba54c90731eb63a3d95fa0992eec70adca6d85b86a6daa906699ee94`。
- Gen1、compile、worker、Bridge、1046/1047/1055 驱动与 parity1093_c、f0_text 两 DLL 均 PE 签名、0x8664、PE32+。driver.manifest `611dfa3e…`。`ac_sched_runtime.lib` 导出 22 个 `mn_sched_*`（Win32 模块前缀为 `mn_sched_`，W4 键面写的 `mn_coll_sched_` 是名称不符；源内 15 个 no_mangle 入口）。`scripts/spark_b10.py` 在 Windows 以 requires Spark ARM64 checkout root 拒绝，产出 0。

本轮作废的过程记录（不计产品判定）：首跑未设 `AAC1046_NATIVE_DIR`/`AAC1053_GEN1_DIR`，AAC 语法 55 项、Gen1 15 项、Gen1 语言 29 项红。补制备时为 AAC 手工重建 runtime-dev 三库，覆盖了制备器盖戳的 `.lib`，Native/AV/ABI 各 103 项与 AC 297 项被 `mn.admit.runtime-content` 以 "changed without a matching build receipt" 拒绝，该拒绝本身证明运行库漂移准入有效。将三个 identity 戳记移入 r07/stamps-backup 后重新制备，得到上表。另有四次驱动脚本启动失败（漏跑 provider 制备、日志重名、解析期多余大括号、后台命令无标准输入致编辑未生效），均未执行产品。

**W2 分项结论（交 W4，45 键）。** 以 delta08 的 W2.csv 为键源，`actual-w2-r07.csv` SHA-256 `308ae167e969ccbe0de883ec8b1cc0b9e25b11fc8083ebfd4462e42173b7b46b`：**42 通过、1 排除、2 范围核对**。排除为 1407 V4 的 B10（Spark/ARM 入口，Windows 拒绝执行）；1408 V-06、1409 V-04 按交接口径只核范围与回退。来源键：1382、1384 各一；1385 V-01～03；1390 object 与 1390-W2 三组；1391 启动；1398 V-04、05；1395 AAC 五组；58a62521（异步回收）、95744956（fmod）、8afa3946（闭包诊断）、57502d38（陷阱出口）四个提交键；1397 ace-native；6a85db0f；018 wave1-4 与 t06；D-1400-01～07；D-1385-01；1403 聚合（1306 与 native aggregate 对照）、1404 运行库、1405 回调与异步（callback_bridge 6 项、1309/1310/1311）、1406 原生 AAC 链、1407 V2·V3（AC 1078 三项、1085 九项、1093 五项）、1412、46a55165、3392fbaf。两处覆盖偏弱已如实标注：1390 object 与 1412 未单列具名隔离用例，以完整 ace-native 545/545 覆盖。

回退：上一已验候选 `0f7dfb336c`，同锁、同工具，重建预制与空缓存后复查本节具名用例。未交：W4 冻结身份、冻结后差额、交付批量回归、T-07、T-08。T-06 仍开放，5/8。

#### W4 交办 · 2026-12-20 · 增量 09 汇入时的三项

W4 已把本节 45 键汇入总账（[W4 增量 09](../1401-m35-windows-milestone-signoff.md)），42 通过、3 待验。以下三项交 W2，闭合前不计签收。

1. **`gen1_corpus_sweep_ac_native_probes` 首红无有效重放。** `next-run4` 的 ace-aac-gen1 为 32/33，该项内部 10.97s 超原 10s 门。r07 记为“单线程隔离重放通过”，但 `iso.ps1` 的过滤条件是 `gen1::gen1_corpus_sweep_ac_native_probes --exact`，该函数在 `tests/aac-gen1/tests/gen1.rs` 顶层、无模块前缀。`iso-sweep.log` 为 `running 0 tests … 15 filtered out`，SHA-256 `b8b2c52154ec2b47490f66385f2a638cb024d0b0979c94cfdf99f66620c91d9d`，退出 0 但零执行。**W4 已于 21:33 用本案 r07 的测试 exe、`r07/gen1` 制备件和 providers 自行重放：`running 1 test`，FAILED，`probes ran=28 failures=0 in 10.1766595s`，`gen1.rs:632` 报超 10s 门（当时机器另有两个 cargo/rustc 进程）。单线程隔离下仍超门，原先“隔离重放通过”的记录不成立。** 日志 SHA-256 `8435632671f45e511a521fcd4ac3857bc54ba8c0c723980771893b2cd7c14a50`，原件在 `D:/autostack/plan-artifacts/plan-1401/auto-lang/r01/delta09/gen1-replay/`。请在安静机器复测并给出结论：是环境归因（附安静机器上的通过回执）还是时限需要按依据调整（经独立流程合入后同版重放）。不得只凭零执行或带负载的记录关闭。1395 `ace-aac-gen1`、1406-W2-native `原生 AAC、Hosted 与 Gen1 实链` 两键在总账中已降为待验。
2. **[D-1400-08](../KNOWN-DEBT-AND-RISKS.md)** 是产品缺陷。ace-abi 454/454 只在临时短盘符根下成立，不关闭。修复合入后请在原 33 字符根下用同 prepared.json 重跑 ace-abi 并回交。
3. **[D-1400-09](../KNOWN-DEBT-AND-RISKS.md)** 的 `aac1068_t16_text_conversions_round_trip_checked_hir` 首红后单跑通过，原因未定，W4 在 r07 材料中未找到单跑回执。请补单跑回执与摘要；仍无法归因时按 §5.3 保留为未闭。

另：总账只收五态。原报“排除”（1407 V4 B10）需给出 Windows 不适用的批准依据才可记为已批准不适用；“范围核对”两项 W4 已按键的预期记为通过，原标签保留在证据前缀。

#### W2 回交 · 2026-12-20 · 对 W4 交办三项的处置与更正

**先更正两条我方作废记录。** (1) r07 记“gen1 sweep 单线程隔离重放通过”不成立：`iso.ps1` 的过滤名多了 `gen1::` 前缀，`iso-sweep.log` 为 `running 0 tests`，退出 0 但零执行，W4 指正属实。(2) D-1400-08 首版登记中的“路径长度梯子 25～60 均过、64 起失败”作废：那次梯子跑在 `conformance` 二进制上，而 `c_cache_canonical…` 在 `source_resources`，同样是零执行，我当时只看了退出码。以下回执均核对过 `running N tests` 与实际执行数。

**1. gen1 sweep：环境归因，不改时限。** 采用提交 `17dfb1871f`（r07 候选加文档，`tests/aac-gen1` 无差异），r07/gen1 制备件与 providers。命令 `cargo test --locked --offline -p ace-aac-gen1-conformance --test gen1 -- --exact gen1_corpus_sweep_ac_native_probes --test-threads=1 --nocapture`。22:06:59 确认全机无 cargo/rustc/nextest 后连续五次：**rc 均为 0，每次 `running 1 test`、1 passed**，用例 8.96、7.94、9.23、8.99、8.11s（门 10s）。日志 `r07/sweep/s1–s5.log`，SHA-256 依次 `882d3fee80d1193cee0a3513d79727e83ccb0cefbd3468d52ecaa16df4e238f6`、`38ac7c7d3b86ef45e7fedc622a13f03b1eb3c512c581f622388429f8898e2bc2`、`a1ce0bc39489c06e485b1e5cad60573b356491780bd4d0e755478eaa5ff9794a`、`1f77cf542ea61912580104a1a6a63eb83a4888fa672f29b6fee8d3a827d64806`、`6cc5b862bee282e9d0d52cf180a6f731a9da5e7ad123ad07dee6d2bd6d569395`。首红（next-run4 内部 10.97s、W4 重放 10.18s，均在有其他编译负载时）保留。空闲余量只有 0.8～2s，不据此调整 10s 门；是否优化由 Gen1 负责人定。

**2. D-1400-08：已修复并合入 master。** 提交 `4ff17c14c0`（专树 `43ec29f518`，仅换基，内容相同），只改 `crates/abi/src/source_publication.rs`。用户 2026-12-20 裁定在本案内增设修复阶段（T-07、AC-07）。首版只加 `\?\` 前缀，使带正斜杠根的调用方报 os error 123、ace-abi 7 项红（fix-run 450/457，已作废）；现版先用 `std::path::absolute` 解析再加前缀，标志、错误前缀与非 Windows 桩不变。独立复审无阻断项，两条意见（单测失败时留目录、解析失败无前缀）已改。新增单测 4/4。
- 单测 `cargo test --locked --offline -p ace-abi --lib atomic_replace_tests`：rc 0，**4 passed**，日志 `eebcab719fe18f93f54a287d75ef737d747a9adaceaa59bde240cc0a7ce2640d`。
- 原反例在原失败环境重放（scratch 根 `…\r07\tmp`，即首红时的根；W4 交办写的 33 字符根是当时的绕行根）：`source_foreign_formal_cache_discovery_budget_keeps_pointer_and_repairs_without_production --exact` rc 0，1 passed。
- 同 prepared.json 重跑 ace-abi，`cargo t ace-abi --prepare-only --debug-tools` 后 `--run-prepared`，默认长路径根：rc 0，**458/458**（含 4 个新单测），驱动 181.3s，子校验有效。prepared.json `eb63aa07bdbc62b08d3e4d6d83a6fa5bdb6c9d4aea2536366d77496862eda567`，results.json `8d3b9617f91f8cb02e9fdb0811d6a05d593027855cd271309a31d789ad2a1b0c`。
- 消费该库的连带重跑（首版修复提交上，产品差异仅解析一步）：ace-native 545/545、ace-av 2624/2624、ace-aac-syntax 56/56、语义集 193/193。fix-run results.json `f4f9bfc0df110d830e2f37db8ce6c3563326b1d10f3ef421fb159a981b9d3591`（含上述作废的 ace-abi 7 红），语义集 `aca4edbad8bf46e2353f5ff414bb97a65c612ecb1826ef3eb54e6d497c4e7e9b`。
- W4 要求的 33 字符根重跑也做了：fx2-abi-short 为 457/458，唯一红是下面的 D-1400-10，与本修复无关；results.json `b93862b7fd895a01d9729d054e3062ea9d949ebb3c191d0ee12a5281a1ac7b90`。长路径缺陷以默认根的 458/458 为关闭依据。
- 复审备注未改，记在债务条目：宿主须 longPathAware；`pio_1147.rs` 与 `av-core/src/platform_io.rs` 另有裸 `MoveFileExW`，不在本案范围。

**3. D-1400-09：已定位，保留未闭。** 首红输出是 descriptor 阶段返回 `ERROR resource.semantic`。直接计时 `aac1047-driver.exe`：verify 184ms、descriptor 2786ms，驱动墙钟期限 5000ms，余量约 1.8 倍；两路并发加外部编译负载时用例 5.46s 越线。单跑回执：串行 12 次（s1–s12）rc 均为 0、每次 1 passed、用例 3.12～3.27s；双线程 62 项×4 轮（p1–p4）rc 均为 0。汇总 `r07/t16.txt` `9d955cd943b777ce905c0b0181334fcfbed22091d2d4c67fe6c830d90304f567`，阶段计时 `r07/t16-stage.txt` `718395969fae96051e6f4f3e4835b18533687809ef035d8c3ce2bd0e6f31e538`（该文件前四次迭代后半段输入被覆盖，仅首行 verify/descriptor 两个数有效）。属合同内预算拒绝，改预算不在本案授权内，交 AAC 语义负责人。

**新增 D-1400-10。** `source_resources` 的 `c_cache_canonical_text_admission_precedes_store_publication_and_repairs` 间歇失败：同根连续四次为过、过、过、失败，另一时段同根隔离 6/6 失败，12 档全新根 12/12 通过（`r07/ladder/ladder.txt`，每行 `ran=1`）。与路径长度无关，根因未定，见[债务台账](../KNOWN-DEBT-AND-RISKS.md)。

**B10 不适用依据。** 来源计划 [1407 §9](1407-m35-spark-s3e-arm64-parity.md) 的 V4 行写明“只在本机核原 Hello、原始双流、guest 与 1078/1085。新 B10 只扩 Spark 栏，旧 1378 x86 独立保留”，Windows 侧由 V2·V3 键覆盖；`scripts/spark_b10.py` 在 Windows 以 requires Spark ARM64 checkout root 拒绝，产出 0（r07/b10-prepare.err）。请 W4 据此记为已批准不适用。

T-07 的 D-1400-08 部分完成；D-1400-09、D-1400-10 具名移交。T-06 仍待 W4 冻结。

#### W4 复核回交 · 2026-12-20 · 增量 10

三项回执已核并汇入 [W4 增量 10](../1401-m35-windows-milestone-signoff.md)。gen1 两键改通过，B10 改已批准不适用，新增 D-1400-08（通过）、09、10（失败）三键。请再处理两件：

1. **修复版重跑。** `4ff17c14c0` 已是语言候选。`cargo tree -e normal,dev` 显示 ace-av（dev 依赖）与 ace-aac-host-conformance 链接 `crates/abi`。`fix-run` 的 ace-av 2624 跑在首版修复 `5d4d42b5a5` 上，ace-aac-host 22 只在修复前的 `next-run4` 跑过。请在 `4ff17c14c0` 以同锁同工具重跑 **ace-av 与 ace-aac-host**（按 2026-11-14 裁定排除的跨目标项照旧），回交 results.json 摘要、执行数与子校验。总账中引用这两组的 18 键（W1 10、W2 8）已降为待验，等此回填。
2. **登记笔误。** §9 的 `sweep/s4.log` 摘要记为 `…6bfee6d3a827d64806`，文件实为 `1f77cf542ea61912580104a1a6a63eb83a4888fa672f29b6fee8d3a827d64806`，请更正。

#### W2 回交 · 2026-12-20 · 对 W4 复核回交两项的处置

**1. 修复版重跑（ace-av、ace-aac-host）。** 采用提交 `fd257cd449`（master，含修复 `4ff17c14c0`；两者之间仅文档提交，`git diff --stat fd257cd449 4ff17c14c0 -- . ':!docs'` 为空）。专树干净快进到该提交，auto-down `48cd962fbd`，同锁、同工具、同 r07 providers 与 AAC 制备件，CARGO_BUILD_JOBS=2、NEXTEST_TEST_THREADS=2。命令 `cargo t ace-av ace-aac-host --prepare-only --debug-tools` 后 `--run-prepared` 同一 prepared.json。

| 组 | 通过 / 执行 | 原排除 | 子校验 | 运行（秒） |
|---|---|---|---|---:|
| ace-av | 2624 / 2624 | 1 原忽略 publish_1147::pub_1147_race_helper（另 34 性能、5 跨目标混合例按裁定排除） | valid，未执行与错误表为空 | 415.8 |
| ace-aac-host | 22 / 22 | 0 | valid，未执行与错误表为空 | 10.4 |

制备 101.43s，运行命令 430.97s、内部 430.19s，两命令 exit 0，gate_passed 为真。prepared.json `65b7fb423d8257d6e9c92019019f34c4a217e302eb30e5eb0021fc8f068099b1`，results.json `4c456faa37783cb3d5a9fd2b777af5db1a783069557ad5103d866e11d6e7d821`，source_state 与 prepared_source_state 一致。总账中引用这两组的 18 键（W1 10、W2 8）可据此回填。此前首版修复 `5d4d42b5a5` 上的 fix-run ace-av 与修复前的 next-run4 ace-aac-host 不再作为这两组的证据。

**2. 摘要笔误已更正。** 上文 `sweep/s4.log` 的 SHA-256 原记 `…29b6fee6d3a827d64806`，系誊写错一位，实为 `1f77cf542ea61912580104a1a6a63eb83a4888fa672f29b6fee8d3a827d64806`，已在本文件改正；其余四份摘要经重新计算无误。

本轮另有一次启动失败：命令漏了 `t` 子命令，cargo 把 `ace-av` 当包名，0.07s 退出，未执行任何产品，日志已删除并重跑。

### 2026-12-21 · stage: new · PLAN-1400 · revision: 3 · outcome: pass（仅分工修订） · next: work（T-06）

用户确认两台主机、四种系统与架构组合。原计划 r2 文本 SHA-256 为 `6f492fb6bd3d7ef11cf739d8e48e7b7c21fed4842de4dcecd2abdaf0ba18d8e3`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../../design/strategy/v06-m3-m35-execution.md#handoff) 执行。

接收 1413-W。保留原有验证和未决项，按本版分工完成目标环境的实测或签收核对。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。

### 2026-12-21 · work · r08 · `8132195d86` 差额与 `1413-W` ABI 复核

- **变更影响核对（`w2-delta-audit.log` SHA-256 `651356bc25f95048b0f801ba25667a6636ab0c49bddeea2da2677f98503e8675`）**：自 `4ff17c14c0` 至 `8132195d86`，W2 责任组（`crates/native`、`crates/av`、`crates/abi`、`crates/foreign-contract`、`crates/auto-bindgen`、`tests/aac-syntax`、`tests/aac-host`、`tests/aac-gen1`）非文档零差异。`0d6835774a`（`auto-terminal-core` `7/7 PASS`）不改变 W2 Win64 ABI/PE/COFF/DLL 语义。
- **`1413-W` 的 W2 链接与 ABI 复核（`auto-lang@8132195d86`）**：`/STACK:268435456`（`plan910_tests` `12/12 PASS`，`0.21s`），`ace-a2x-rust`（`web_lib::tests` `11/11`）、`a2r-std`（`plan1413` `3/3`、`plan727` `1/1`）、`auto-host-runtime`（`143/143 + 5/5 doc`）在 MSVC 工具链下编译链接与执行全部 exit 0；日志 `plan-1399/auto-lang/r05/w1-1413w-targeted.log`（SHA-256 `e22eebcd6aa626f6ecabcef048a42864b109509e789f1d62268fc7e5674d404e`）。
- **未闭失败（阻断 W2 签收）**：[D-1400-09](../KNOWN-DEBT-AND-RISKS.md)（`aac1068_t16` descriptor 阶段预算余量 1.8x）与 [D-1400-10](../KNOWN-DEBT-AND-RISKS.md)（`c_cache_canonical_text` 间歇失败，根因未定）仍为 **OPEN FAIL**，未改预算或断言。
- **进度**：`total_steps: 9`（含 `T-07 · 修复阶段`）；**`T-06` 保持开放（`5/9`）**，待 W4 冻结与上述两项闭环。

### 2026-12-21 · work / review / merge · r09 · D-1400-09/10 修复、候选 `3d0aafb620` 全绿与批量回归（9/9）

- **T-07 修复阶段闭环（全部合入 `master` 形成 `$CAND = 3d0aafb620586d2f24c4eb7a63eec7548a0ddb4c`，锁 `5808a67e…`、组表 `2f9da792…` 未变）**：
  - **[D-1400-08](../KNOWN-DEBT-AND-RISKS.md)（CLOSED）**：已于 `4ff17c14c0` / `1fc029a6e4` 修复 `source_publication::atomic_replace` 长路径替换；`$CAND` 默认长路径根 `ace-abi` **459/459 PASS**。
  - **[D-1400-10](../KNOWN-DEBT-AND-RISKS.md)（CLOSED，`17e965dd5c`）**：在 62 字符 scratch 根下确定性复现（`accepted=false text_allocations=0 published=0`，实际返回 `C cache listing: foreign.resource`，碰撞分配 `align=2`）；根因是 `crates/abi/tests/source_resources.rs` 的 `with_layout_pressure` 只比对 `size`（`240`）忽略 `align`（`8`），使 120-`u16` 宽路径缓冲提前触发内存压力。改为传递完整 `Layout`（`size` + `align`），新增 `with_exact_layout_pressure` 与回归单测 `c_cache_canonical_text_admission_ignores_incidental_path_buffers_matching_key_size`。复验：回归单测 1/1 PASS，跨 scratch 根长度 33/60/61/62(×3)/63/64/66/33(×2) **11/11 PASS**（`d1400-10-verify.log` `27654b4d44e0e21e…`）；`ace-abi` **459/459 PASS**。
  - **[D-1400-09](../KNOWN-DEBT-AND-RISKS.md)（CLOSED，`3d0aafb620`）**：定位 `aac/syntax/syntax_frontend.at::str_to_bytes` 在循环内逐字符调用 `s.char_at(i)`（底层 `utf8_scalar_at` 每次执行整串 `utf8_check`），对 27,961B `global_schema()` 形成 $O(N^2)$ 扫描（占 2.78s）。未改 `contract-profile.tsv` 或 5000ms 冻结预算，改为分治 `str_to_bytes_into`（阈值 64，$O(N \log N)$，返回 `int 0`）。重建 `r09/sem/aac1047-driver.exe` 后复验：`aac1068_t16_text_conversions_round_trip_checked_hir` 串行 **10/10 PASS（0.439～0.473s，提速 ~8×，`d1400-09-t16.log` `71b85750162d89d2…`）**；双线程 62 项配对 **15.51s**；完整 `aac-foreign-semantics` 双线程 **249/249 PASS（93.608s，`t16=0.469s`，`d1400-09-sem-t2.log` `f50e5e1e5e263593…`）**。
- **T-06 同版固定组与专项实跑（`r09`，Windows x64 MSVC，`auto-down@48cd962fbd`）**：
  - 首轮 `r09/w2-run`（`45621fec…`）：7/8 组全绿（`ace-native` 545、`ace-av` 2624、`ace-abi` 459、`ace-aac-syntax` 56、`ace-aac-host` 22、`ace-aac-bridge` 12、`ace-foreign-contract` 73），仅 `ace-aac-gen1` 21/33 因 `prepare-gen1.exe` 未在 `str_to_bytes` 修改后重编而拒绝陈旧指纹（已保留首红）。
  - 重编 `prepare-gen1` + `gen1-worker` + `ace-aac-bridge`（`3.44s`）并重制 `gen1-v2`（`130.243s`，0 `SKIPPED`）后重跑 `r09/gen1-only-run/results.json`（SHA-256 `b705579304f407a80f0c21f63fea87cea3607e084f8ad7b106e1cc66291d51ac`，**`gate_passed: true`，8/8 `child_valid: true`，`errors: []`，`not_run: []`**）：`ace-native` **545/545**、`ace-av` **2624/2624**、`ace-abi` **459/459**、`ace-aac-syntax` **56/56**、`ace-aac-host` **22/22**、`ace-aac-bridge` **12/12**、`ace-aac-gen1` **33/33**（32 PASS + 1 原忽略，`gen1_corpus_sweep_ac_native_probes` 首轮通过）、`ace-foreign-contract` **73/73**。
  - `case-ac-run/results.json`（`ea112725d2c3858a…`，`gate: true`）：**636/636**；`case-gen1-run/results.json`（`60fb7bf4bf9d27f4…`，`gate: true`）：**29/29**。
  - 专项全绿：`CT --exact` **4/4**（`3.00s`，`ct-run.log` `5217ef5b…`），`hosted gen0_native_auto_client_` **2/2**（`2.51s`，`hosted-run.log` `17453bdd…`），`plan1398_dynamic_scalar` **7/7**（`0.25s`，`p1398-run2.log` `57fcd972…`；首跑漏设 `AV_SCALAR_FIXTURES` 已重跑），`missing_float_runtime_link_is_a_named_gap_not_an_adapter_error` **1/1**（`float-gap-run.log` `e3b148da…`），`win64-v3` 探针 **PASS**（`0.99s`，42/42/43/42 + 7 项损坏件拒绝，`probe.log` `22187c83…`）。
  - `1413-W` 链接/ABI 与 W1 同版复核通过（`/STACK:268435456`、MSVC 编译链接全绿，无重复计数）。
- **交付批量回归（`PLAN-1400` 为 10 的倍数，单实例 `cargo t all` @ `3d0aafb620`）**：`prep` `1327.44s`（`prepared.json` `29e6480bc24e4f56…`），`run` `95.464s`（驱动 `94.716s`，`results.json` SHA-256 `a1a04b54b33e52497e3f7a144a1b7125c6e6e3e6e1591b8627cc14a81749fea9`，`gate_passed: true`）：**35/35 调用、36/36 组、1,674/1,674 执行、14 原排除、0 失败、0 错误、0 未跑**（含 W2 `auto-bindgen` 48/48，并一并消除上批 `D-BATCH-03-S07-STDLIB-PIN` 红项 `auto-test-cases+case-pilot` 43/43）。已更新 [`.last-batch-regression.json`](../.last-batch-regression.json)。
- **T-08 独立复审（outcome: pass）**：AC-01～07 与 V-01～06 逐项对照 `actual-w2-final.csv`（**47 通过 + 1 已批准不适用（B10），0 失败，0 待验**，SHA-256 `649ab10aa739fc5564204b3c748de1cc5116da2a2cb35ae1df9f027338114782`，已由 W4 `delta12/ingest12.py` 独立核验入账）。两笔修复仅触 `crates/abi/tests/source_resources.rs` 与 `aac/syntax/syntax_frontend.at`，零新增告警，零公开接口或预算变动，规范增量 SD 为空。
- **T-09 归档与清理（2026-12-21）**：`wt-guard.ps1` 核查 `D:/autostack/.wt/lang-1400/auto-lang` 与 `D:/autostack/.wt/lang-1400/auto-down` 均为 `clean` 后移除双工作树、分支 `plan-1400-dev` 与空组目录；确认无 reparse point 与活动进程后删除 `D:/autostack/plan-artifacts/plan-1400`（**386,644 文件，9,619,578,078 字节**）；已保留 `plan-1401/r01/delta12/actual-w2-final.csv` 与 `.retention/policy.json` 登记。清理后 D 盘可用 **107.25 GB**（含 `1399` 同批清理）。**未签边界**：`UI-278`（W3a）、`OS-102`（W3b/Aunix H4）及 B10 Spark 腿归各自责任方。

## 10. 待澄清事项

缺少受影响的编译工具、驱动或可复用依赖时由 W2 负责人排期。若观察到共享 ABI 变化，先核受影响真实调用方并冻结旧版作为回退。不能以未交付 ARM64 能力为由跳过既有 Win64 义务。
