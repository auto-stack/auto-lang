---
plan_id: PLAN-1400
status: executing
feature_name: M3.5 W2 · Native、Win64 ABI、PE/COFF、DLL 与缓存兼容验收
author: [Codex]
created_at: 2026-12-19
updated_at: 2026-12-19
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-ac, auto-abi, auto-av]
current_step: 1
total_steps: 8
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
| [1385](archive/1385-m35-ac-native-target-identity.md)、[1390](archive/1390-m35-ac-aarch64-object-emission.md)、[1391](1391-m35-ac-aarch64-startup-and-elf.md) | 目标选择、原 Win64 ISA、PE/COFF、缓存、链接、双流与退出 | ARM64 对象和 Linux ELF 由原案在 Linux 验，W2 不运行对应测试 |
| [1398](1398-m35-linux-ffi-scalar-provider.md) 和后续 S4b/c | Win64 标量、浮点、DLL 准入、运行与回收，按触面加聚合、回调和异步 | S4a 不承担 S4b/c 尚未交付的承诺。后续有交付须追加检查 |
| [1395](../design/strategy/v06-m35-delivery-roadmap.md#d3)、D4 和共享运行时 | 原生驱动、Host/Bridge、外部工具、PE 和 ABI 消费点 | W1 验可移植语义，W2 只核受影响的原生和集成路径。M7 认证单独保留 |

## 3. 技术栈

Windows AMD64、MSVC、Rust、Cargo 固定组、Cranelift、独立 C/Rust 夹具、现有 Native 驱动和 PE/COFF 检查工具。对测试所用编译器、链接器、库和运行环境逐一核版本。测试动态库只用受信来源和本案隔离副本。

## 4. 需求分析与背景调查

依据 [v0.6 总路线](../roadmap-v0.6.md#v06-m35)、[Design 83](../design/83-spark-native-linux-and-arm64.md#windows-acceptance)、[本期分派](../design/strategy/v06-m35-delivery-roadmap.md#w2) 和[交接指南 §9](../guides/m35-spark-execution.md#w-handoff)。2026-12-19 用户批准 W 线，Spark 对已交付的 Linux 范围独立归档。以各仓已采用版本、交接记录和实际消费者确定本案范围。

- 读取 [Win64 既有 ABI](../specs/auto-abi/windows-x64-v01.md)、[FFI 能力](../specs/auto-abi/ffi-capability-gap-audit.md)、[Native 缓存](../specs/auto-ac/mir-native-cache.md)。核 `crates/native/src/mn_target.rs`、`emit.rs`、`cache.rs` 和 `crates/av/src/foreign_source.rs`、`crates/av-core/src/foreign_exec.rs` 在采用版本中的实际路径。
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

本案验证现有承诺，计划不改产品、公开接口或既有规范。本期检查和判定写入 §9，复审核实无合同变化时 SD 为空。若发现产品问题，保留失败并交责任仓处理，修复按采用版本回验。归档只更新 W 路线的结论、证据位置和未签边界。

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

## 7. 验收标准

| ID | 阶段 | 关闭条件 |
|---|---|---|
| AC-01 | work | V-01、02 Win64 目标、缓存及恢复正确。 |
| AC-02 | work | V-03 真实 PE 与原生运行时可用，受影响拒绝和失败保旧成立。 |
| AC-03 | work | V-04、05 Win64 调用、加载、生命周期和已交扩展有独立参考，不能由 Linux 成绩代签。 |
| AC-04 | work | V-06 责任组与真实消费者完整，首败闭合并交 W4。 |
| AC-05 | review | 独立复审全部工作条件，核原件、覆盖、反控、失败与重放，排除同数换项、假通过及过期证据。 |
| AC-06 | merge | 冻结采用版本的必要并集已验，结论和未覆盖边界已交 [W4 · 1401](1401-m35-windows-milestone-signoff.md)，复核变更及回退依据，完成归档和本案清理。 |

## 8. 执行步骤

- [x] T-01 · work · 独立读取 1385、1390/91、1398 及后续计划，分配 W1/W2 的 AAC 责任，核首批可复用证据。V-01、06，AC-01、04。
- [ ] T-02 · work · 接 T-01，核 Win64 旧入口、目标身份及缓存 A/B/A，先做高风险早验。V-01、02，AC-01。
- [ ] T-03 · work · 接 T-02，对采用版本实跑 PE、双流、错误与恢复。V-03，AC-02。
- [ ] T-04 · work · 接 T-01 和首个 FFI 样本，可与 T-02/03 的准备并行。核 Win64 真 DLL、位权、原生对照及负控。V-04、05，AC-03。
- [ ] T-05 · work · 接 T-03、04，按接口实际采用补原生 AAC、资源回收与跨模块消费者，核 W1 已有结果的适用性。V-05、06，AC-03、04。
- [ ] T-06 · work · 接 T-05 及 W4 冻结身份，重验失效证据与修复，交 W4 分项结论及回退。V-01～06，AC-04。 同时交 M3.5-W 的来源键、复用依据和未闭项。
- [ ] T-07 · review · 接所有 work 项。独立复核 AC-01～04、V-01～06，抽查一次真实原始结果和一项变异拒绝，核来源、遗漏、警告及规范影响。记录提交和结论。AC-05。
- [ ] T-08 · merge · 接独立复审通过。核冻结后差额并重跑受影响项，写 §9、更新路线和归档链接，登记接收范围。按本仓守卫核本案材料与工作树清理，未闭项不得冒签。AC-06。

**批量回归另计。** 本案编号为 10 的倍数，实际交付时按仓规核对 `.last-batch-regression.json` 的 `covered_commit` 和当期里程碑批次。需要补跑时由主检出负责人预约单实例 `cargo t all`，避开其他 Agent 的批量窗口，按 Windows 范围核子项终态，交 W4 引用。立项和分项早验不触发全量。

## 9. 复审记录

2026-12-19 · stage: new · PLAN-1400 r1 · outcome: pass · next: work（T-01）。用户已批准 M3.5 Windows 集中验收，依据 Design 83 §1.1.1 与联合路线 r13。只做过立项静态核查，所有平台实跑与签收均待执行。

登记来源键、工具、库与 PE 来源、实际进程、用例和参考、首次失败、重验、排除与旧件恢复。1385 的历史记录和后续提交须分别核实。

2026-12-19 · stage: new · PLAN-1400 r2 · outcome: pass · next: work / T-01。按用户批准的 M3.5 路线 r16 修订。本期 Windows 迁移案内分工负责 Native、FFI、DLL、目标缓存与运行库。 保留原状态、已验范围与历史记录。此处只评审计划，不计产品实测。

### 2026-12-19 · work · r2 · Windows 早验

T-01 · 唯一专树见 §5.1，`plan-1400-dev`，材料轮 `r01`，早验基面 `9b8f5026f500e4327281b604b7217e746f0b25af`，同组 auto-down `48cd962fbd4ada8bdc9411ceaf1e5cdd125aace9`，W4 最终候选待定。用户指定 Windows，避开 1397。按 `git diff --numstat 81f8488cfb9e3cddad6c5a102ee9f9d73e3ddcd7 9b8f5026f5 -- crates Cargo.* .cargo scripts/fixed-tests.py scripts/test-groups.toml` 核 1385 落地后这些路径仅组表新增 portable-frontend 11 行。g10/g11 为旧证据，保留磁盘中断及后续重放。D-1385-01 的 .bss 仍单列，A09 当前标量路径不覆盖，console 不缓存。1390 在途，1391、1398 草案，未见相应实现落主，S4b/c、D4 到件再增验。预查点可先验旧 Win64，不能代签后续增量。

与 1399 T-01 分工确认。W2 接 1395 原生 ace-aac-syntax 1046/1047、适用 CT、ace-aac-host、ace-aac-bridge、ace-aac-gen1 1053 和 case-aac-gen1-language-parity。原生预制按同版 lexer、grammar 与工具重新制备，核实际 PE、manifest、调用及 SKIPPED。W1 只执行 D3 可移植三组及路径反控。共同 AV 用例保留一个执行身份。1398 七参双 provider 与缺件、坏摘要、符号拒绝和释放等到同源向量交付再对照，旧函数指针单测单列。本轮不触发交付批量回归。

#### T-02 准备 · 增量 02

W4 新增 `1397-W2-Native`，现领 19 键。专树从 9b8f5026f5 干净快进至 `404d6124870a343399e8bc5dfc566ee03f53f789`。承接 [W4 的历史首红与同预制重放](1401-m35-windows-milestone-signoff.md)，不将 556 个 Native 旧通过项算作本次执行。Git 核实 `load_provider_for_native` 扩展 GNU 编译条件，Windows 既有判据保留。新 SysV、.a 及目标检查只在 Linux AC 制备入口，Windows 不执行该腿。复核原 Win64 的产物、缓存与 DLL 仍需真实证据。

MSVC 工具目录 14.44.35207，cl 19.44.35222.0，link 14.44.35222.0，项目链接器 rust-lld。Cargo.lock、组表 SHA-256 前缀 f5eecabe5c876438、2f9da79214a3ce06。以 `python -B scripts/fixed-tests.py <组> --select-only` 分别核 Native、case-ac-language-parity、ace-av、ace-abi 以及接收的 5 个 AAC 组，共 9 项，0.713s。case 两项为 Case runner，其余 nextest。静态筛选不算执行。含跨目标发射的混合样本不在 Windows 运行。

W4 增量 03 已接收第 20 键。6a85db0f00 的 ace-source-ast 与锁发生变化。保留 404d612487 作为旧版早验点，正式冻结时重核受检声明到 COFF、PE 和真实输出，不以 1397 旧版组替代。等待 W1 先用本机窗口，Win64 具名执行、ABA 重开与深层错件尚未计入结果。

**交接 · work · 1/8，下一步 T-02。** 与 W1 共用同一 Windows 测试位，21:46:35 仍有 musk-055 校验和 Rust 子进程，占用时间见 1399，不重复统计。当前专树 `404d612487`。本轮仅完成选组和源码核对。材料区 `r01/win64.rs` 为未编译的临时验证源码，拟以 MnDriver::with_store 分次重开，main 返回 42/42/43/42，第二和第四次 forbid_codegen。核发射与命中、机器码、PE 真实退出、元数据单轴拒绝及重算外层摘要后的错机器类型，另接 §6 双流、陷阱及保旧。未启动产品构建或测试，不以早期收据代签，未保留后台进程。

## 10. 待澄清事项

缺少受影响的编译工具、驱动或可复用依赖时由 W2 负责人排期。若观察到共享 ABI 变化，先核受影响真实调用方并冻结旧版作为回退。不能以未交付 ARM64 能力为由跳过既有 Win64 义务。
