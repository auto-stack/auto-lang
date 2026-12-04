# auto-ac

> PLAN-896当前组织：上述ACE相关实现统一属于`experimental/ace/Cargo.toml`独立workspace（单Cargo.lock/同树target），各子目录为成员包，不再是独立workspace。实现包ace-core（前端/Checked HIR/verify/链接），native包ace-native，共享lowering包ace-lowering；CLI auto-ac-prototype的实际新二进制名以Cargo manifest为准。普通语言cargo t不构建ACE；cargo t ace选择常规集合，模块常规组排除`::performance::`，显式ace-perf保原专项和适用条件。

> **Status**: experimental
> 路径：`experimental/ace/crates/core`（ACE workspace成员，bin `ace-core`，"ac-probe" 为历史文档名；**前端/Checked HIR/verify/链接**层，无 lowering） | 技术栈：Rust + rust-lld；native lowering 在 `experimental/ace/crates/native`（`ac-mn`，Cranelift 0.126.2）

AC（计算核心 profile）原生 AOT 闭环：Checked HIR → **共享 Typed MIR** → Windows x64 COFF → PE 原生执行。
**HIR → 原生执行与有限源码 profile → 原生执行均已完成**；PLAN-745 的
[source-core-i32.md](source-core-i32.md) 提供 A1–A3 源码闭环，PLAN-772 的
[source-scalar-i32.md](source-scalar-i32.md) 提供标量扩面（减/除/余、全序比较、
同类 eq/ne、一元、布尔短路、条件 for）。PLAN-871 起旧 HIR 直达 lowering 已退役，
后端选择/身份/退役规则见 [native-backend-and-retirement.md](native-backend-and-retirement.md)。
完整语言面、AAC/ACC native 自举与其它能力仍由后续计划承接。

## AAC 基线合同（PLAN-1044 已交）

AAC（用 Auto 实现 AC 编译器主体）的 CS/CL 分账、主体归属与信任边界、桥/代际
合同、资源 profile、供应矩阵（F01–F10）与阶段/跨仓交接契约已由 PLAN-1044 冻结，
规范见 [aac-baseline-and-subject.md](aac-baseline-and-subject.md)（schema
`autolang.aac-baseline/1`，准入校验器 `crates/auto-lang-core/src/test_cases/aac_baseline.rs`）。
本文件继续描述现行 Rust AC（reference 与历史阶段）。
PLAN-1046 已交 [AAC 源码前端](aac-source-frontend.md)，含 Auto 实现的规则程序执行、
源码快照和编辑、CST/AST 投影、位置与模块候选目录，已验证 Windows A2R 与 AC 阶段入口。
完整 AAC 自举仍由 1053/1054 独立验收，阶段切片由 1045–1052/1056 各包原门关闭。

## AAC Gen1 语言对等阶段（PLAN-1053 已交切片）

PLAN-1053 已交 AAC Gen1 整机阶段切片（2026-11-22，review pass，归档收据见
`docs/plans/archive/1053-*.md`）：全主体 60 模块单产物 Gen1 可执行入口
（`ace-aac-gen1-conformance` 的 `prepare-gen1` 车道：boot exe = AC(mn) 真 PE，
compile exe = 1047 语义驱动复用的整机编译命令）、工具身份三 manifest 钉扎、
机器后端走 1051 bridge（协议无源码字段）、PE 导入面只含 OS 系统 DLL、
corpus recipe `ac-aac-gen1/native-run-v1` 与固定组 `case-aac-gen1-language-parity`
（target `gen1`；共享语言语料逐 check 接手，AV/A2R 视图零爆半径）、
CL 矩阵重放零失配。共享接面修复：a2x-rust `lower_coll` 的 moved_locals
分支/循环感知合并（原控制流不敏感误杀曾致 AAC prepare 车道不可用）。
规范增量见 [../auto-test-case/aac-language-parity.md](../auto-test-case/aac-language-parity.md)。
具名缺口（pipe `lower.method`、未约束泛型形参、CL 族 53 例）按 §10 登记归具名
owner，Gen2/3 代际验收仍归 PLAN-1054，本切片不签整个 AAC。

## AAC 代际固定点与独立认证基线 Navigation（PLAN-1054 Phases 1–3）

PLAN-1054 已于受控里程碑下完成 Phases 1–3（`docs/plans/archive/1054-aac-generations-and-independent-certification.md`），细节见 [AAC 独立认证基线](aac-certification.md)：
- 同源全树 `Gen1 → Gen2 → Gen3` 自编译（86 模块 Boot 与 73 模块 Compiler）已打通，经 `pe::normalize_pe_for_determinism` 归一化后 `Gen2 == Gen3` 零字节差异，且六份 PE 导入面均通过 `verify_declared_runtime_imports`。
- G2（16 MiB `verify_abc` 墙）与 1051 编译宿主桥 `Mode::NativeHostedCollections` 已关闭，同时严守既有 `MAX_VERIFY_ANALYSIS_BYTES = 16 MiB`、`MN_FLAGS` 与非宿主运行时上限合同。
- **未关闭边界**：完整 CL 矩阵（`T-14`，首轮 `31 PASS / 551`）因缺失核心语言子系统保持 `cert.cl-incomplete`（已记 [KNOWN-DEBT-AND-RISKS](../../plans/KNOWN-DEBT-AND-RISKS.md) `D-1054-CL-INCOMPLETE`），未签发完整 AAC 证书，余量拆分至后续独立 Plan。

## 目标与范围

- 消费 `verify::CheckedModule`（唯一合法来源），**经 `auto-mir-lower` 降到共享 Typed MIR**；
  无寄存器/SSA 残留进 checked 层。`ac-core` 自身不含 lowering、不依赖 Cranelift。
- 目标平台 Windows 11 x86-64（`x86_64-pc-windows-msvc`）；调用约定 WindowsFastcall；bool 内部/传参
  均为 i32 0/1。
- 静态库/DLL/热重载/生产 ABI 冻结不在本层（Native ABI RFC 主线，不因 exe 里程碑延后）。

## 工具链（T-01 收据冻结）

- 后端：shared MIR（`auto-mir-lower`）→ `ac-mn`（cranelift-codegen/frontend/module/object 0.126.2，
  `ObjectModule::emit()` 直接产 per-unit COFF，多对象链接）。旧 `src/native.rs` 已删除。
- 链接：首选 rust-lld `-flavor link`（sysroot 内路径可预测）；MSVC link.exe（vswhere 定位）为备选，
  双链路实测通过。PATH 上的 `link.exe` 是 Git coreutils——必须绝对路径取 MSVC 链接器。
- SDK：注册表 `KitsRoot10`（本机 D:\Windows Kits\10，10.0.26100.0）→ 已知根回退 →
  `AC741_SDK_UM_LIB` 环境覆盖；kernel32.lib（um/x64）为唯一链接输入。
- 发现逻辑源：`src/link.rs`（`AC741_RUST_LLD` 环境覆盖可注入故障用于测试）。

## 入口与启动

- CLI 入口 = 零参数、返回 i32 的已声明 Function DefRef（`--entry <DefId>`；intrinsic/签名不符拒绝，
  跨模块 id 歧义拒绝）。
- 生成的 `ac_start` 包装器通用（不按 fixture 硬编码）：调用 entry → `ExitProcess(结果)`；Auto 函数
  不直接作为 OS 加载入口；PE 以 `/entry:ac_start /subsystem:console kernel32.lib` 无 CRT 链接。
- HIR 模式模块内函数名即 COFF 符号：重名在 backend 阶段拒绝；intrinsic 按声明 symbol 文本作 import。
- 源码模式入口按源码函数名查 DefId；源码 native 符号加 sf_ 前缀，用户可合法声明
  ac_start/ExitProcess；不改变 HIR 身份/绑定与 OS 入口包装。

## 溢出 trap（测试 profile 约定）

- `add_i32`/`mul_i32` 的 `overflow: trap` 走独立错误退出：检测（可移植有符号溢出判定 / i64 加宽比较）
  → `ExitProcess(70)`。退出码 70 为**测试 profile 约定**，不是全语言异常 ABI；正常测试入口退出 0。
- 不依赖 Rust debug overflow、不回绕出正常结果（native_execution 边界测试锁定）。

## 能力门（capability）

- 文档 `requires`（hir 级）声明的能力必须由 `--capability` 显式提供才可 build（`capability.missing`
  拒绝）；无静默跳过路径。
- `hir.test.trace.v1`：测试专用 trace 能力。实现为 `test-support/` 独立 no_std 静态库
  （`hir.test.mark_a`/`hir.test.mark_b` 经 kernel32 直写 stderr），`--support-lib` 显式链接；
  **不实现任何 Auto 函数、不解释 HIR**，非生产字符串/I/O/插件 ABI。

## CLI 与制品

- 源码模式 check-source/build-source 必须显式 source profile——**已注册三档**：
  `auto.source.core-i32.draft`、`auto.source.scalar-i32.draft` 与
  `auto.source.record.draft`/`auto.source.text.draft`（未知值用法错 2，各域支持/拒绝面互不扩大：
  scalar 拒 while、core 拒 for/新运算符、record 增名义 record 面且旧域拒绝
  该面）。源码 →
  Atom/span表 → 真正 bind/verify（按域分派 descriptor 与 verify 入口）→ Checked
  → 与 HIR 模式共用 finish_build/native/link/发布尾部。支持/拒绝、0/1/2、trace、
  来源映射与无固定嵌套排除见两份源码规范；一键 scripts/verify-ac-source-745.ps1
  与 scripts/verify-ac-scalar-767.ps1。
- HIR 文本模式 check/build 按文档头三重身份选择**已注册 descriptor**（core/
  scalar），未知身份 `bind/bind.descriptor-unknown` 受控拒绝，不猜测不回退。
- build-source 收据在同一发布事务内记录 source profile、**HIR 三重身份**
  （schema/revision/profile）与输入 hash；源码函数 native 符号 sf_ 前缀与
  入口规则两域一致。

- `auto-ac-prototype check <file>`：bind+verify，诊断 `file:line:col: error[stage/code]`；退出码 0/1/2
  （成功/流水线拒绝/用法错）。
- `auto-ac-prototype build <file> --entry <DefId> --output <exe> [--capability N]... [--support-lib L]...`：
  产物 `.obj`/`.exe`/`.ac-link.txt` 收据落 `--output` 目录；**失败构建不覆盖既有成功制品**：
  exe/obj/收据全部先以进程唯一暂存名构建，发布前备份既有制品，**任一步失败（收据暂存/备份/
  三次发布）整体回滚**——暂存文件（含已链接 exe）全出口回收、还原备份、清除已放置文件；
  回滚自身受阻返回 `link.restore` 诊断并列出幸存备份路径（不吞错、不为无残留删唯一旧制品）；
  **清理（remove/rename）失败同样不吞**：`link.cleanup` 诊断携带原失败、事务提交状态
  （NOT committed / COMMITTED）、每个自有残留路径与实际 OS 错误（NotFound=已回收；
  目录=用户占位，不删不计）；发布已提交但备份回收受阻单列 COMMITTED 状态、不伪称普通成功；
  **pre-publish 的 `link_object_staged` 两错误出口（链接器非零退出、执行器错误
  spawn/deadline/containment/wait）同受此约束**：自有暂存 exe 回收受阻时同样以 `link.cleanup`
  报告原失败+残留完整路径+实际 OS 错误+NOT committed+恢复办法，不得仅返回
  `link.failed`/`link.deadline` 而吞掉删除错误；用户占位目录永不备份/删除；
  SENTINEL 前置失败与准备/备份/发布各阶段失败测试锁定。
- 全部子进程（工具发现 rustc/reg、链接 lld、运行 exe）走带硬截止时间的执行器；
  **单一单调截止同时覆盖进程等待与输出收集**；**受控启动**——子进程以 CREATE_SUSPENDED
  起跑、入 Job（KILL_ON_JOB_CLOSE）后方恢复执行（ToolHelp32 快照恢复主线程），
  首个指令前必被管控、后代无法在约束外创建（r3 的 spawn→分配窗口与后代逃逸已消除）；
  **约束失败=受控拒绝**：安全收口（挂起态终止+wait）+ `link.containment` 诊断，
  不先放行子进程再无声降级为 detach；任一出口关闭 Job 即终止自有子树并 join 回收
  reader（无 detach 分支）；子进程退出后后代继承管道不再绕过截止；stdout/stderr 并发
  排空防管道阻塞；输出以 read_to_end+lossy 转换，不返回截断的成功输出（read_to_string
  全有全无 UTF-8 校验遇本地化输出会丢弃合法前缀）。
- 一键验证：`scripts/verify-ac-741.ps1`（§6 全命令 + CLI 实机构建运行 + 主仓门禁；PS 5.1 兼容，
  异步管道读防死锁；含 `cargo check --all-targets` 零 warning 健康检查）。

## text profile（PLAN-770）

- [source-text.md](source-text.md)：str/Str/char 首批有限值语义合同
  （字面量/索引/比较/码点转换、拥有-借用语境与 `.move`、清理责任不变式、
  能力与运行期合同门）。
- `runtime/text`：独立 workspace 静态库（23 符号内部 ABI：LIT/CONCAT/
  CLONE/TEXT-SCALARS/FREE 生命周期 trace、eq/ne、RT-FAIL 失败通道、
  预算/故障注入控制面 + `<lib>.contract.json` sidecar）；**实验性内部
  ABI，非生产模块 ABI、非 ACC Cranelift 桥**（774 D-05 边界重申）。
- source/HIR→native 文本编译：verify_text → TextResourcePlan → 独立 text
  lowerer → 真实 PE（V-02..V-09 真实运行实证，4096 深链探测帧）。
- text-record 组合未立项：770/771 各自 pass 不构成组合验收（774
  interface-contract §6）。

## record profile（PLAN-771）

- [source-record.md](source-record.md)：名义 record 的首批有限值语义合同
  ——声明（含前向引用/无环）、位置/命名构造（源码序求值 + 值捕获不变式）、
  字段路径读写、嵌套 record、聚合参数/返回（ABI-D/E）、`static fn` 与只读
  实例方法、显式 `mut` 参数与 per-call 排他；source/HIR→native 闭环经
  24 步门禁 23 例与 57 测试实证（V-01..V-10）。
- 内部 ABI 边界重申（774 D-05）：非生产模块 ABI、非 ACC Cranelift 桥；
  存储不重叠义务（目的地不相交门控 + 操作数求值位捕获）为 lasting rule。
- text-record 组合未立项：770/771 各自 pass 不构成组合验收，第二合入者
  必须在新整合基线重放全门禁并重新 review（774 interface-contract §6）。

## text-record 组合 profile（PLAN-782）

- [source-text-record.md](source-text-record.md)：拥有 Str 字段 record 的
  首批有限组合合同——派生资源分类（传递闭包）、完整根显式 move/深 clone、
  拥有形态 allowlist（let/assign/return/ctor 四位）、字段视图与替换（字段
  写永不复活已移出根）、770 清理不变式全套扩展至资源 record 根、统一
  跨类型 LIFO、短路聚合临时跨嵌套存在标记、故障双通道（CLI 测试面注入
  既有 runtime 控制符号 + 组合域部分输出 trap 前回滚）。
- source/HIR→native 闭环经 25 步联合门禁 11 例与 90 测试实证
  （V-01..V-12，含 5 个真实故障注入 oracle）；runtime/text 23 符号零新增。
- 770 gate 的 per-plan scope 步在 successor 树按**归因裁定**消费：782
  gate 实跑其全程，断言唯一 [FAIL] 即该步、被标集恰为本计划域内 artifact
  且 ⊆782 允许清单（真实越界仍红）。

## entry-unit 源码 profile（PLAN-862）

- [source-entry-unit.md](source-entry-unit.md)：真实程序前门——`fn main() int`、
  `fn main() void`（Unit 结果）与单文件脚本（顶层语句序列，尾值为结果）三形态
  互斥；入口唯一性/零参/全路径返回/尾值规则全部具名拒绝；Unit 是**结果位专属**
  类型（参数/局部写 `void` 命名 `source.unit-placement`，字段/place 由 HIR/MIR
  层守护）。
- 新域独立身份：源码 `auto.source.entry-unit.draft`、HIR
  `auto.hir.entry-unit.draft/1/entry-unit-draft`；既有四 profile 的字节/语义与
  `void`/表达式语句的拒绝面零漂移。Unit **没有 native lowering**——本 profile
  仅由 AV 执行（[auto-av/entry-and-unit-profile.md](../auto-av/entry-and-unit-profile.md)），
  其余消费者显式拒绝，不落半条链。

## 数据/资源合同（PLAN-774）

- [data-resource-contract.md](data-resource-contract.md)：文本/标量聚合首批的
  共同类型（i32/char/内部宽度）、文本规则（UTF-8/标量索引/字面量与转义）、
  str/Str 逐语境、受限借/拥有前门（8 码）、内部 ABI 五类形态、资源合同
 （完整账本/u64 全精度计数/预算/失败分类/trap 边界）——经六轮独立复审收敛，
  770/771 以其为唯一接口来源（interface-contract.md 为消费面明细）。
- 探针 workspace：`experimental/ace/tests/data-runtime/`（独立 Cargo
  workspace + no_std shim staticlib，64 探针测试 + 永久记账状态探针；一键门禁
  `scripts/verify-ac-data-resources-774.ps1`）。**非生产 ABI、非语言 feature
  支持声明**；text（str/Str/char）与标量 record 的共同合同已冻结、实现层仍
  open（List 未冻结，仍为后续 owner）。
- char/str/List/完整 int 宽度的语言实现状态仍 open（合同≠实现，双态表述）。

## 独立产物契约探针导航（PLAN-783）

- [artifact-contract.md](artifact-contract.md)：A00–A12 编译产物统一契约（身份/
  引用/失效/信任规则;实际 codec 面=A00/A04/A07/A09/A10）。
- [artifact-probe.md](artifact-probe.md)：`experimental/ace/crates/artifacts/` 独立
  实验 workspace 的支持面、冻结预算、协议与限制清单。
- 探针**不改变 ac-core 语言面、不新增生产入口**（ac-core 零产品依赖由
  dep_audit 永久断言）;六轮独立复审（R1–R6）反例全部以永久回归钉面。

## Atom 语法实验导航（PLAN-787）

- [../auto-syntax/project.md](../auto-syntax/project.md)：有限双 profile 语法
  服务独立 workspace（snapshot→grammar→CST→结构查询；实验命名，不决定未来
  仓/产品品牌）。
- core 投影 adapter 仅**对照**（差分 oracle），不替换编译入口；生产 parser
  零切换（compatibility_ 审计断言）。
- A01/A02/A03 的真实语法生产者接入（加法扩展）：见
  [artifact-contract.md](artifact-contract.md) 语法产物节与
  [artifact-probe.md](artifact-probe.md) 787 扩展节。

## 边界与已知限制

- 不宣称：完整 Auto 源码编译（仅两个独立 source profile，旧 AST 未接）、生产 ABI 冻结、DLL/热重载、Linux 发布验收、
  AAC 自举、性能承诺。
- 标量扩面的 MIN%-1 trap70 是 scalar-i32 profile 固定测试语义，不推导全语言/
  生产异常 ABI；char/str/List/完整 int 宽度仍 open。
- 单模块 lowering；跨模块调用/动态分派不在本层。
- 工具链发现依赖本机状态（注册表/env），CI 化需先固化 SDK 路径策略。

## 相关 plan

见 [plans.md](plans.md)。

## ABI probe 导航（PLAN-797）

- 公共 AutoABI 候选 profile 的域/版本/支持边界见
  [auto-abi/](../auto-abi/)（candidate 状态、Windows x64 有限面、
  conformance 与缓存基准）；生产 Auto 前端与旧内部 profile **仍原状**，
  本导航不扩大源码支持面。774 内部 ABI-A–E 与 `autoabi` 公共候选
  profile 分属不同兼容域，见
  [data-resource-contract.md](data-resource-contract.md)。

## AutoDown TestCase 入口（PLAN-788 引用式导入）

- AutoDown 用例可声明 ac 源码或原始 HIR 经 `auto-case` v2 检查/构建/执行：引用
  式 fixture（payload 生成期内嵌），不迁移语料、不退役旧门禁（`cargo test
  --manifest experimental/ace/crates/core` 各套件保持）。
- p15 评估序与 p16 trap 前可观察输出经 **trace-marks 具名支持库**（capabilities
  `hir.test.trace.v1` + `support_lib: "trace-marks"`，worker 构建/链接 PLAN-741
  marks runtime）落地。
- 字节保真生产者：V-06 经**产品消费腿**覆盖（NUL/CRLF 为可比对 oracle 字节、
  非法 UTF-8 经协议链路逐字节保真）；core/scalar 语言内非 ASCII 输出无可表达
  内建，随 text 批次导入。
- 通道合同见 `docs/specs/auto-test-case/profile-v2-native.md`（auto-test-case
  模块属主）；语料 `crates/auto-lang/test/cases/ac-native/`（42 case + 账本）。

## MIR-native 实验后端（PLAN-818，加法 consumer）

- 818 在独立 workspace（`experimental/ace/crates/native/`）建立
  `CheckedMir → CLIF → 函数 COFF → rust-lld → PE` 新通道并与 AV/旧 HIR-native/
  独立 expected 对拍；语言面/私有 ABI/授权 trace 见
  [mir-native-scalar.md](mir-native-scalar.md)，单元缓存/增量/资源/周转见
  [mir-native-cache.md](mir-native-cache.md)。
- 818 是既有 producer/consumer 面的**加法消费者**：消费 798 共享 MIR
  （A08'）、828 函数增量会话、783/787 受管 store（A09' 单元 COFF+manifest）、
  788 AutoDown 正式 recipe 通道（`ac/mir-native-scalar-v1`，mn 词表）；旧
  profile/producer 不因 818 扩面，不回溯宣布生产默认迁移。
- 既有生产入口（ac-core 前端/旧 CLI/旧 native emitter）保持不动；旧
  HIR→native 参照路径保留。

## 闭包单函数前端生产（PLAN-912）

闭包源码暖编辑按单函数粒度生产：驻留前端（函数/lambda 目录 + 创建点事实 + 受检
registry）之上，lambda 单 body 快路径与 owner body 复用路由使未改单元（含同 owner 兄弟
lambda）全阶段零生产、同对象/代际；整模块 truth 路径保留为冷/非快路径，whole 轴在暖
路径必须为 0。单函数闭包凭证（`verify_closures_function` + `ClosureBodyFacts`）供
lowering 直接消费；`AcceptedSourceState` 只读导出交 PLAN-913 的来源绑定恢复（R3 未闭）。
详见[closures-function-production.md](closures-function-production.md)。

## 源码闭包域（PLAN-865）

auto.source.closures.draft 是显式选择的实验性源码 profile，使用独立 HIR 域和 descriptor。它基于集合与入口/Unit 源码面，增加函数类型、lambda、有序捕获分析和间接调用。源码编译经既有 HIR→MIR 路径，进入 av.closures/1 session；不增加 native closure ABI，也不改变默认源码 profile。详见[source-closures.md](source-closures.md)。

PLAN-863 增加实验性 [host-console 源码域](source-console-output.md)：typed print/eprint 与 int/Unit/script 入口，仅 AV console probe 消费；产品默认路由不变。

## PLAN-889：显式集合native消费

原864合法集合/Variant源码经共享MIR→native机器链，单独recipe/worker、真实拥有值清理、
source函数候选/坐标与深验恢复；正式suite40检查使原14L/V native源码格关闭，其他引擎格和W/在线帧gap保持。
见[native合同](../auto-mir/native-collections-variants.md)；旧五域/recipe/cert键集/legacy退役不变。

## native 源码诊断事实通道导航（PLAN-911）

- 规范：[native-source-diagnostics.md](native-source-diagnostics.md)（`mn.source-diagnostic/1` 快照、
  全部生产出口、worker `source-v1` 互斥结果、父侧严格准入、正式事实落点、入口支持矩阵、具名边界）。
- 关联：[mir-native-scalar.md](mir-native-scalar.md)（源码拒绝原子/首失败停）、
  [mir-native-cache.md](mir-native-cache.md)（零缓存写入）、
  [../auto-av/resident-function-install.md](../auto-av/resident-function-install.md)（`EditOutcome.rejection`
  只读出口与 attempt 计量）、[../auto-test-case/profile-v2-native.md](../auto-test-case/profile-v2-native.md)
  （`mn.diagnostics` 与严格准入）。
- 残余 owner：`syntax-not-converged` 严格 fallback 端到端触发形状（828 引擎）；`OwnedSourceMnSession`
  暖 API 的 typed 诊断入口（未接，非本通道声称支持）。

## 直接 AC 共享语料入口（PLAN-1144；PLAN-1163 扩为语言车道）

公共语言语料的直接 AC 视图是**同一份 Auto 源经受检 CST 语言前端与共享 Typed MIR 到原生 PE**
的车道。现行判据是**语言 lane 优先、标量 lane 保留**：

- 目标视图：`auto-case run --target ac` 只选择 `probe`/`run` 且 recipe 为
  `ac/mir-native-language-v1`（语言车道）的检查（固定组 `case-ac-language-parity`，suite
  `crates/auto-lang/test/cases/language.suite.ad`）。`av`/`a2r`/`gen1` 视图不变，互不选择。
  `ac/mir-native-scalar-v1`（标量事实面）保留为独立 recipe：其行集与诊断词表不随语言车道
  迁移，前端宽度已由语言车道接管（PLAN-1163）。
- 每行的独立预期：正例声明进程 exit（真实 PE 的退出码），诊断例声明该车道自己的
  stage/code（`source-v1` 源码诊断通道）。跨车道复制预期不是合同——stage 词表不同
  （如 AV 的 `verify` 与原生面 `typecheck`）时以本车道实测为准并具名记录。
- 入口边界（PLAN-1163/1170 → PLAN-1164 扩容，2026-12-04）：
  - 语料规模经 T-01 并库由 37 文件 / 625 Case / 2,009 check 扩至 **41 文件 / 645 Case / 2,029 check**，活跃 `ac-direct` 检查由 337 增至 **408**（`ac/mir-native-scalar-v1` 原 21 行义务与 `ac-native.suite.ad` 回归套件零变化）。
  - 直接 AC 语言车道面域边界（详见 [script-entry-and-result-observation.md](script-entry-and-result-observation.md)）：
    - **脚本入口（`auto-script` / `.as`，N1）**：属于直接 AC 义务，复用 `compile_language_source_with_metadata` 路径扩展名路由（无需独立新前端 profile）；20/21 行转 PASS，1 行（`py.mixed.1133.list-pure`）越过脚本入口止于后端 `mn.unsupported.place`（owner `PLAN-1068`）。
    - **文本/对象返回值（`channel: text|object` + `result`，N3）**：属于直接 AC 义务，通过每请求 nonce 认证的 `MN-LANG-RESULT` stderr 传输帧与 `console.stdout` 解耦判值；18/18 行转 PASS。
    - **Rust/C 外部 Provider（F1）与节点 CPU Oracle（F3）**：属于直接 AC 义务；消费 `prepare_tools.py` 预备的 `f0_text` / `parity1093_c`（`.lib` + `.dll`）实机原生调用（5/5 PASS），节点行复用 979 `observe_age_h0` 校验 `nodes`（1/1 PASS）。
    - **Python 外部 Provider（`use.py`，F1 67 行）**：**明确不属于直接原生 AC PE 面域**（独立 PE 不内嵌 CPython 运行时，归 AV 与 A2PY 车道），保行记 `AC-SCOPE-PYTHON`（owner `PLAN-1164`），直接提交由 `mn-worker` 具名拒绝 `mn.unsupported.foreign-python`。
    - **运行期 Trap 观测（`D-1144-04`）**：语言车道附加 nonce 认证 `MN-LANG-TRAP <nonce> <mn.trap.*>` 帧以支持 `Stage::Run` 精确判定（8/8 PASS），同时保持非语言 `MN-COLL-TRAP code=N` 逐字节不变。
  - **PLAN-1171 扩容（2026-12-04，已归档）**：接入 `ace-source-cte`（`prepare_ct_language`，`ac.source.cte.scalar/v1`）与多文件/包前门（`compile_language_project` 复用 `compile_package_product_auto_prepared` + 按文件 `source-v1` 诊断绑定），并将 100 条直接 AC 行（52 换用 `ac/mir-native-language-v1`、10 `Verify`→`typecheck` 对齐、14 CTE、24 包/多文件）晋级至 **508 PASS / 135 SKIP / 0 FAIL / 0 ERROR**。其余 135 SKIP 分为 67 `AC-SCOPE-PYTHON`、67 `PLAN-1223`（后端/lowering/模块全局/runtime-value/variant-arm）与 1 `PLAN-1226`（`cookbook.asynchronous.002_timeout`）。
  - 其余语义/后端缺口仍按 [feature-organized-corpus §2.1](../auto-test-case/feature-organized-corpus.md) 具名保行（`D-1144-C*` / `D-1144-01` / `D-1163-02` 归 `PLAN-1068` 逐行接管）；AV 专属运行时（trace/取消/生成器状态机）仍具名保留。
- 原生执行事实：working-exe 为 `mn-worker`（MIR→CLIF→函数 COFF→rust-lld→PE），
  报告带 worker 与 toolchain 身份；错误的 exit/stage/result/stdout/nodes/trap 预期、缺失 prepared provider root 或运行期改输入都会使行或门失败。
