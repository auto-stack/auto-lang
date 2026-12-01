---
plan_id: PLAN-1061
status: archived
feature_name: ACE Linux专属测试隔离与原生Linux虚拟机执行
author: [Codex]
created_at: 2026-11-14
updated_at: 2026-12-01
plan_revision: 4
current_step: 9
total_steps: 9
depends_on: [PLAN-1040, PLAN-1041]
supersedes_spec_components: [docs/specs/auto-test-case/module-selection.md, docs/specs/auto-test-case/ace-test-policy.md, docs/specs/auto-ac/linux-native-platform.md, docs/specs/stdlib/design/native-stdio.md]
new_spec_components: [docs/specs/auto-test-case/ace-linux-suite.md]
touched_goals: []
affects: [auto-test-case, auto-ac]
---

# [PLAN-1061] ACE Linux专属测试隔离与原生Linux虚拟机执行

## 0. 变更摘要

2026-12-01 r4。以可 SSH 访问的 Aunix 为目标，Windows 原生工具链负责交叉构建和 SCP 交付，Aunix 负责产物准入与本机运行。首个里程碑为命令行 Auto Hello World，按同源记录 AV、AC、A2R、A2C 实跑。随后回接 1040/1041 的原 11 项义务。平台路线依次通过 Linux Rust FFI、Iced 最小窗口和 AGE 实窗，后继验收见 §5.5。维持 drafting、0/9 和原依赖。

执行用户2026-11-14新裁定：**测试不再使用WSL；Linux专属测试/计划只在虚拟机的原生Linux环境显式执行。** 增加 `cargo t ace-linux` 专项组，与 `ace-perf`同样为显式入口；普通Windows计划、`cargo t ace`、所有普通ACE模块以及Windows `ace-perf`均不准备、不运行Linux专项，不启动WSL。

当前已查明直接泄漏为1040的8项和1041的3项，共11个原测试身份，均直接挂在ace-native的conformance普通入口。它们目前依赖WSL路径/进程/信号运输，部分测试体还启动Cargo构建。需要隔离入口、改为Linux原生执行、前置准备与新旧义务对照；只改组名/加ignore或在Windows失败后跳过不算完成。

r2明确用户进一步确认的用例视角：**用例假设当前进程已经在真实Linux环境中，直接测试该环境中的程序和OS行为。** VM的创建、启动、连接与仓库/工具准备在测试外完成；测试本身没有WSL发行版、Windows路径转换或Windows远程启动Linux的包装层。此“假设”是运行前提，不能在Windows里mock成Linux并据此报告原生Linux通过。

本轮形成修订合同，ACE 实施和计划内运行待 work。1040/1041归档历史保持原样，当前规范的“唯一WSL验收渠道”由本包交付后的新规则取代。

允许在VM执行尚未就绪时先交付Windows隔离切片：该切片只含普通/PERF过滤、旧Windows可运行WSL测试入口隔离、错误宿主的准备前拒绝及对应治理/说明；必须在同一实施树完成独立phase review与冻结Windows门后再落地。LinuxVM组运行义务仍pending，计划保持executing，不能宣称Linux已可用或本包完成；新增Linux运输代码不借此省略自己的验证。最终仍由T-08/09完成全包review/merge，阶段记录不提前勾选完整任务。

## 1. 目标

- Windows普通/聚合/性能入口对Linux专属case零选择、零Linux专属工具准备、零WSL进程；普通计划不以Linux验证作为review/merge门。
- `ace-linux`只在非WSL的原生Linux x86-64 VM内显式运行，在Windows/WSL入口前置拒绝，不先探测发行版、启动虚拟机、编译或下载Linux工具。
- 11旧身份逐项保持功能义务，WSL运输专属义务按新裁定退休/替换，跨目标混合case保Windows与Linux各自真实执行及身份拒绝关系；不在Linux上用模拟PE执行冒Windows结果。
- 用 Windows 原生工具链交叉构建绑定源码的 debug/test 产物，显式 SCP 交付 Aunix。先验收 Auto Hello World，再验证真实 ELF/AV、双流原始字节、退出/信号、取消与进程树清理。
- 全树扫描所有Linux专属测试、命令、script/recipe/配置入口及间接WSL调用，超出首批11项的增量也逐项归属，不只修一个慢case。
- Windows侧隔离证据与Linux VM实际运行证据分开。未提供VM或未实跑时记录NOT_RUN/阻塞，不能用Windows排除证明Linux通过。

本包交付命令行跨编译与原生验证入口。完整标准库和 Rust FFI 的 Linux 验证交 1063 及实际 ABI owner，Iced 和 AGE 交图形宿主 owner。本包按实际目标和 OS 行为归属跨平台共享算法测试。Linux专属目标/OS行为测试归Linux专项；普通平台中立算法由实际合同判定，任何Linux腿均不能从普通组间接执行。新用例仍受10秒硬门，原迁移用例的规模/故障义务不因成本裁剪。

## 2. 架构方案

采用三个独立选择面：

| 入口 | 选择合同 | 执行环境 |
|---|---|---|
| 普通ACE组 / ace聚合 | 原职责条件 AND NOT performance AND NOT linux | 普通计划所在宿主；Windows不跨到Linux |
| ace-perf | performance AND NOT linux | 原正式套件环境；不隐含Linux腿 |
| ace-linux | linux（可含linux::performance） | 独立原生Linux VM、显式运行 |

Linux测试放入独立Cargo integration target（拟 `ace-native/tests/linux.rs`，注册 `[[test]] name="linux"`）并以 `linux::`根命名空间组织，Linux编译条件使Windows普通/bare Cargo测试不构建其可运行测试体；其他真实Linux测试包按所有权加入显式组。普通/perf表达式都排除Linux命名空间，避免将来新package或嵌套模块漏标。

显式交付链由 Windows 实施树交叉构建最小目标、生成产物清单并通过 SCP 暂存到 Aunix。Aunix 先做平台与产物准入，再用本机路径运行该组。SCP 与会话启动发生在测试入口外。Windows 普通入口排除 Linux 专项。Windows 和 WSL 直接调用 `cargo t ace-linux` 时，在发现和准备前拒绝。静态列表仍可展示该组。

## 3. 技术栈与工作位置

沿用 ACE 现有后端、Cargo 固定组和 Python 准入治理。首选已验证的 Windows rustc + Zig GNU 路径，并按实际依赖固定目标 ABI、链接器和工具版本。可独立静态交付的工具按实测选择目标。真实 Linux ELF 编译/链接的专属用例仍在 Linux 专项执行，相关目标工具随包交付并单列耗时。

未来唯一实施树 `D:/autostack/.wt/lang-1061/auto-lang`，分支 `plan-1061-dev`；在Windows用原生Git/PowerShell创建与维护，**不调用WSL/bash启动WSL**。必要兄弟树以原生Git放同组，不用junction/symlink。材料唯一scope为 `D:/autostack/plan-artifacts/plan-1061/`；Linux VM本地临时输出的绝对路径、owner、清理条件在开工登记，回收验证摘要到统一scope，merge逐项对账全部VM/Windows输出。不得借用其他计划目录。

## 4. 需求分析与背景调查

### 4.1 授权、基线、规范与并行计划

用户明确 Linux 测试使用独立 Aunix VM，并选择保留 Windows 检出和构建缓存的交叉编译路径。先从命令行验证开始，Linux Rust FFI 实跑后才验证 Iced Hello World，随后进入 AGE。本轮为计划修订。2026-12-01 取材 `de357f06d08c383083c1e1ceb9c2e54b50bf3dd0`，开工重绑实际提交与依赖。

[总览](../../specs/overview.md)、[固定组](../../specs/auto-test-case/module-selection.md)、[ACE策略](../../specs/auto-test-case/ace-test-policy.md)、[Linux平台规范](../../specs/auto-ac/linux-native-platform.md)、[native stdio](../../specs/stdlib/design/native-stdio.md)及[1040](1040-ace-linux-native-elf-and-syscalls.md)/[1041](1041-ace-native-stdio-and-console-unicode.md)为来源。旧规范明确WSL是当时唯一Linux验收渠道，此条被本次用户裁定取代，不作为新验收约束，也不改写归档证据。

[1060](1060-ace-regular-test-latency-audit.md)正在治理普通测试成本，本包独立承担Linux用途隔离与VM运输迁移。1060其他模块可继续；Windows ace-native的完整组预算在本包隔离落地后重冻集合，不能继续用WSL计时或把排除Linux冒作优化Linux本身。本包不等1060整包完成，和其owner协调test-groups/fixed-tests/prepare-tools写窗与debug准备的冻结切片，避免双写与环依赖。967/946等普通计划同理，不要求它们带Linux腿。

2026-12-01 开工授权与基线：用户通过 /goal 授权 PLAN-1061 r4 的实现、独立复审、合规修复和合入，并指定 visus@192.168.29.131 为 Aunix。基线 de357f06d08c383083c1e1ceb9c2e54b50bf3dd0，实施树 D:/autostack/.wt/lang-1061/auto-lang，分支 plan-1061-dev。同组只读 auto-down 456c86ac886f9781e56f6153ce9aa41cd59e5c8e。Windows 材料 D:/autostack/plan-artifacts/plan-1061/，Aunix 材料 /home/visus/plan-artifacts/plan-1061/，均由 PLAN-1061 持有，落地清理。SSH 确认 Aunix 为 VMware 中的 NixOS 26.05、原生 x86-64 Linux 6.18.57。Windows Rust 1.98.0、Zig 0.15.1。源码写入独立工作树，Aunix 以 SCP 交付的产物在本机运行。

### 4.2 已核实际接线

- `native/tests/conformance.rs`无专项隔离地include `linux_elf_1040` / `console_out_linux_1041`；后者为 `cfg(all(windows, target_arch="x86_64"))`，表明这些目前是Windows→WSL测试，不能直接认为搬到Linux就能运行。
- `native/src/linux_exec.rs`包含wsl.exe构造、wslpath转换、PID文件/sh包装、截止时跨WSL定点清理；直接调用者是上述两份case。必须退出WSL测试链，换成Linux本地进程实现；Windows遗留测试调用不能回退到它。
- 1041 `out01_av_linux_runner_bytes_nul_both_streams`在测试体内 `cargo build --target x86_64-unknown-linux-musl`；1040也有Linux runner构建helper。准备须前置，runner来源/目标/摘要与本次源码绑定。
- `elf03_cross_target_cache_identity_and_restore_admission`混合Windows真PE构建/运行与ELF/缓存拒绝，须拆职责，保原Windows twin的exit7/stdout与Linux缓存/跨格式拒绝。LinuxVM不能执行此Windows腿；可在VM生成/检查COFF格式字节，但不冒PE实际运行。
- `scripts/fixed-tests.py`当前没有Linux专项group/platform准入；实际选择要同时处理普通与PERF，不只改ace-native一个表达式。
- `process_capture.py`有non-nt分支，仍依赖 `native_meter.workload_environment`；T-01/05需查其Windows ctypes导入以及非Windows路径，真实Linux发现/计量/截止必须可用，不能仅有CLI列表。
- 当前外层工具编译、nextest配置与Windows运行时规则由1060及原owner维持；本包Linux准备只选必要本地target，不全编Windows SDK/worker，也不触发release。

### 4.3 当前来源和历史原件摘要

- 已知目标为 `visus@192.168.29.131`，NixOS 26.05、x86_64、glibc 2.42。此前仅用独立 Rust 打印样本确认 Windows 的 GNU 动态 ELF 与 musl 静态 ELF 均可经 SCP 到 Aunix 校验哈希并原生执行。ACE 真实 target 和完整包仍由本计划取证。
- 当前代码核到 `experimental/ace/crates/av-core/src/bin/mn-linux-av-runner.rs`、`experimental/ace/crates/a2x-rust/Cargo.toml` 与 `experimental/ace/crates/a2x-c/Cargo.toml`。AV Linux runner 已有源码，是否可直接承接最小 Auto 同源用例及实际 A2R/A2C 生成入口由 T-01 有界核验。
- 当前 1040、1041 用例文件 SHA-256 前 16 位分别为 `6d78085d17db52d1`、`e54740120ec5c3bf`。当前 `test-groups.toml` 和 `fixed-tests.py` 分别为 `04d6c3191a613fe9`、`7394cf4a58da1cb5`。下表为 r1 历史来源。

| 文件 | bytes | SHA-256 |
|---|---:|---|
| `experimental/ace/crates/native/tests/cases/linux_elf_1040.rs` | 29667 | `b8e2e48853a624e3d7ed90b9095dbe01de135b74a8ddb23919057f187f174609` |
| `experimental/ace/crates/native/tests/cases/console_out_linux_1041.rs` | 7867 | `4db5648c733a817a8cd84e345c706e9c46f94f07164ac1c267df32be3b47dfd9` |
| `experimental/ace/crates/native/src/linux_exec.rs` | 8203 | `87d6010b69a2fdc5620a2c3c9505a269421decd430f965e05881fefbe426c67e` |
| `scripts/test-groups.toml` | 58332 | `49de17b324db63b1c7004c5ae5fb1534bad41723d8a0b41d5e455e054c9ea281` |
| `scripts/fixed-tests.py` | 29758 | `075888cf4613ef1642582b423f64e4de1da047d960d0bf12991bbd0b06306ad4` |

## 5. 详细设计

### 5.1 首批11个真实测试的新旧义务映射

以下新全名为计划约定，最终以真实nextest发现冻结。函数调整/拆分允许等价命名，但每项旧断言必须有明确去向。纯WSL发行版解析的运输合同退休记录不可伪称原样通过；替代LinuxVM环境准入是新增测试，需≤10秒。

| 旧身份 | 原真实检查 / 必须保留的义务 | 新归属 / 拟身份 |
|---|---|---|
| `linux_elf_1040::elf01_linux_elf_real_run_bytes_and_exit` | 真实ELF执行、stdout/stderr UTF-8/NUL、exit42、无动态依赖 | `linux::linux_elf_1040::elf01_linux_elf_real_run_bytes_and_exit` |
| `linux_elf_1040::elf00_wsl_environment_resolution_negative_control` | 旧WSL发行版/路径解析拒绝；WSL运输义务退休，改为LinuxVM环境/错误平台准入反控 | `新LinuxVM准入反控（旧WSL专用身份退休）` |
| `linux_elf_1040::elf02_syscall_fourth_arg_openat_mode_and_errno_classification` | openat第四参mode、真实文件mode/内容与裸errno分类 | `linux::linux_elf_1040::elf02_syscall_fourth_arg_openat_mode_and_errno_classification` |
| `linux_elf_1040::vmem_ac_linux_anonymous_region_lifecycle` | 匿名mmap/munmap、页粒度、borrow/budget/释放/退出账本 | `linux::linux_elf_1040::vmem_ac_linux_anonymous_region_lifecycle` |
| `linux_elf_1040::elf03_cross_target_cache_identity_and_restore_admission` | Win/ELF身份、A09-ELF恢复与跨格式/错轴/损坏拒绝；拆分真PE执行腿与Linux腿，保同源关联 | `linux::linux_elf_1040::elf03_cross_target_cache_identity_and_restore_admission` |
| `linux_elf_1040::elf04_undefined_external_symbol_link_red_control` | 未定义外部符号真实链接失败关闭，不伪造成功 | `linux::linux_elf_1040::elf04_undefined_external_symbol_link_red_control` |
| `linux_elf_1040::elf05_av_linux_same_sources_cancel_and_caps` | 相同Auto源码AV真Linux执行、值/取消/caps、mmap/文件/errno状态 | `linux::linux_elf_1040::elf05_av_linux_same_sources_cancel_and_caps` |
| `linux_elf_1040::elf06_ac_wsl_deadline_targeted_kill` | 真实失控ELF截止和精确清理；替换为Linux本机进程/后代组终止及无残留见证 | `linux::linux_elf_1040::elf06_linux_deadline_targeted_cleanup` |
| `console_out_linux_1041::out01_av_linux_runner_bytes_nul_both_streams` | AV Linux runner双流字节、NUL/emoji、kind2、guest值20与资源退出零残留 | `linux::console_out_linux_1041::out01_av_linux_runner_bytes_nul_both_streams` |
| `console_out_linux_1041::out01_ac_linux_elf_bytes_and_audit` | AC ELF相同输出源双流字节/退出与依赖审计 | `linux::console_out_linux_1041::out01_ac_linux_elf_bytes_and_audit` |
| `console_out_linux_1041::out04_ac_linux_sigpipe_default_disposition` | 超过64KiB写入遇断管，真实SIGPIPE13及不挂起 | `linux::console_out_linux_1041::out04_ac_linux_sigpipe_default_disposition` |

ELF-03的Windows twin回普通Windows native测试，其原义务不新增、也不删除；Linux与跨格式部分归ace-linux。原函数内 `... || true` 这类非敏感断言不能当有效oracle，T-04据既有ELF/COFF magic及缓存拒绝合同以真实反例核其覆盖，不借迁移缩减义务。

全树另扫描实际 `cfg(target_os="linux")`、Unix/POSIX测试、Linux目标/ELF/裸syscall、WSL封装、脚本、Case recipe与prepare工具。静态命中需与原生身份/用途对照。`auto-tool-execution`的Unix生命周期tests属于共享执行基础设施，只有Linux专属腿才登记到专项/VM入口，不能将Windows功能覆盖整体删除；非ACE仓的Linux义务列实际owner和独立VM入口，不擅自扩展ACE全部workspace。

### 5.2 组、目标与准入

拟注册 `ace-linux`，`domain=ace`、`all=false`。首批 Cargo 目标取 `experimental/ace` 下 `-p ace-native --test linux`，选择范围为 `linux::` 命名空间。T-05 冻结预构建包的执行方式，复用该组的目标和选例定义，并与固定组的 nextest 发现结果对账。VM 入口须能执行已上传的测试二进制与随包工具，无本机 Cargo 构建或全仓检出依赖。有新扫描包时只登记实际 Linux 目标。保原并发和资源要求。

所有普通ACE组、ace-workspace、ace-adapters及正式ace-perf的最终有效表达式都排除linux；配置守卫须覆盖根/嵌套命名空间、group alias及 `--test-name`导航不绕过。`cargo t`/all/ace不得自动展开ace-linux。Linux宿主上运行普通ace组也排除Linux专项，只有显式ace-linux才执行。

环境准入要求：原生Linux x86-64、记录VM系统/内核/架构/工具链与仓库修订；WSL kernel/WSL环境特征拒绝，不运行wsl命令作探测。Windows或WSL调用 `cargo t ace-linux` / `--discover-only` 在准备/编译前给非零明确错误，不能返回空集成功或NOT_APPLICABLE当LinuxPASS。未知/不支持架构明确失败。

Windows普通/bare Cargo也不编译WSL测试体：旧conformance移除两模块的普通include，新Linux integration target使用 `cfg(target_os="linux")`。在Windows即使裸 `cargo test`也无可运行Linux用例；配置排除之外还有编译入口隔离。单测/测试helper需要的WSL生产函数退役或改为显式不支持，不允许cache miss或环境缺失后自动启动WSL。

### 5.3 Linux VM本地执行与构建准备

- 替换内部Linux执行helper的WSL运输：VM本地绝对路径、argv直接执行、原始stdout/stderr、退出码与Unix信号分轴；不能经文本管道损坏UTF-8/NUL。
- 真实截止/取消必须清理本次拥有的进程及后代（Linux进程组/既有受管执行设施），保PID生命期身份和反控；不得杀整个VM、其他进程或用“父超时”代替无残留证据。SIGPIPE13不能被exit0或普通退出码混淆。
- Windows 显式交叉构建测试二进制、Linux AV runner 及实际所需工具，与夹具和清单一起上传。清单记录源修订、依赖锁、目标/ABI、构建命令、工具/profile、测试集合、各文件路径和 SHA-256。T-05 用最小 target 实测并冻结可复跑的构建、上传和执行说明。
- Aunix 入口从登记的本机目录校验目标、包和必需文件，绑定本机可执行路径再发现和执行用例。缺失、过期、错目标或改动产物时具名失败，禁止用例隐式构建 runner。测试组与清单必须可对账，空集合不得通过。guest syscall/ledger 合同保持。
- ELF被测产品编译/链接的专属正确性测试保留为Linux专项并计入case耗时；runner、独立oracle/工具自身的编译前置。构建host工具与执行Linux被测产物分别报告；Windows普通测试绝不因此启动Linux工具。
- Linux驱动不导入WinDLL/Windows Job接口；保Linux可用的真实终态/截止/清理观测，不能伪造Windows资源数字。无观测值如实记UNOBSERVED，测试时间使用真实墙钟。
- 核 `output_admission.py`、runtime临时根、配置别名和tool路径的Linux可用性；VM输出只准入T-01登记的原生绝对scope，不把Windows的D盘字面量当Linux路径，也不为方便放开任意输出目录。错误平台的拒绝仍早于这些输出/准备副作用。

#### 5.3.1 用例直接以原生Linux为前提（r2）

用例接收当前Linux环境已经准备好的路径/工具，直接调用本地进程/文件/OS API。测试层不感知VM产品、宿主Windows或如何进入Linux；宿主准入检查与VM调度属于外层执行入口。逐项改写原显式WSL调用及可达helper：

| 原测试依赖 | Linux用例改写规则 | 保持的oracle |
|---|---|---|
| `wsl.exe --distribution ... --exec <exe>` / `run_wsl_argv` | 直接以argv执行当前Linux文件系统中的ELF/预构建AV runner | 完整stdout/stderr原始字节、guest值、退出码/信号 |
| `wsl_resolve_path` / `wslpath` / Windows盘符路径 | 用当前Linux临时目录、原生绝对路径与本地文件元数据；无D盘或/mnt盘符映射假设 | 文件内容/mode、输入来源、独立oracle与清理 |
| 发行版名称、`WslEnv`、WSL缺失/错误发行版测试 | 退休WSL运输前置；外层核真实Linux运行条件，保或补本地缺工具/不可执行文件/错误输入等准入反控 | 环境/准入错误不能冒guest语义错误或PASS；新增控制≤10秒 |
| Windows终止wsl.exe后再跨WSL杀PID | 本地受管进程/进程组，按本次拥有的子树截止/取消并验证退出与无残留 | 原超时分类、精确清理、无误伤、正常邻例 |
| 测试内准备 Linux 发行版、编译 runner 或安装工具 | 测试外由 Windows 交叉构建和 SCP 上传，Aunix 外层入口准入。case 只消费已准备的本机路径 | 工具/源码/profile/目标绑定，缺失具名失败，禁止 lazy build 或 WSL 回退 |

不能将 `wsl.exe` 简单改名、用另一层shell/SSH/脚本继续间接调用，或仅把旧模块移到新目录。review追踪测试体→helper→实际子进程路径，确认是直接Linux执行；旧名称/历史映射文档可保留WSL文字，但可执行测试路径不含WSL依赖。Linux OS行为仍需真实VM实跑，mock只用于外层准入/治理负控。

### 5.4 守恒、负控与成本

迁前冻结旧11身份、原条件和原断言→迁后Windows twin/LINUX义务/退休WSL运输三方表。首批迁后测试条数可能因ELF-03拆分与环境反控替换变化，不能硬用“新11条”代替守恒。新名真实发现、选中/排除、实际执行分别留记录。

新增准入/隔离/工具准备反控每例≤10秒，review超时/缺测时判needs_fix；原迁移Linuxcase保原规模、signal/取消/预算/错误合同，逐项报耗时。Windows普通模块预算由1060核除去Linux后的完整真实选择，不把Linux隔离数字当编译/运行优化倍率。联合验证及其构建前检查全机其他agent测试/编译，有竞争等待并通知用户，显示具体组/阶段/阻塞对象；这不是允许继续WSL作基线的理由。

### 5.5 按能力递进的验收与移交

| 顺序 | 实际入口与可观察结果 | 归属 |
|---|---|---|
| 1. Auto Hello World | 同一最小 Auto 命令行源，AV 在 Aunix 执行，AC 生成 Linux ELF 后执行，A2R/A2C 分别生成 Rust/C 并由 Windows 目标工具链构建后执行。各路径独立比对 `Hello, world!\n` 的 stdout 原始字节、空 stderr 和 exit 0，记录生成/链接/运行各环节。 | 1061 T-05/07，V-HELLO |
| 2. Linux 控制台和进程 | 复用 1040/1041，按普通输出、双流和原始字符、退出/信号及其余原用例逐步扩大。验完 §5.1 的所有原义务。 | 1061 T-04/07，原 V-05/06 |
| 3. Linux Rust FFI | 优先复用 967 的最小 Rust provider 源和生成 shim，证明 Auto 经正式 binding 在 Aunix 调到真实 Rust 函数。候选为 `f0_text.rs` 的 UTF-8 字节长度，输入 `汉字` 预期 6，并见真实 dispatch。错 ABI 或缺符号应在调用前具名拒绝。 | [1063] 与 [967 的 ABI owner]按实际平台实现和验证范围承接。全面 FFI 沿原合同 |
| 4. Iced Hello World | 取得 Linux Rust FFI 证据后，用最小独立 Iced 程序走 wgpu 后端打开 COSMIC Wayland 窗口。记录实际 adapter/backend、首帧、正常关闭和运行依赖。 | AutoUI 宿主，证据供 [1074] 的 Linux 工程和宿主验证复用 |
| 5. AGE 实窗 | 取得 Iced 最小窗口证据后，进入 AGE 的 AutoUI 源与事件，首个可点用例验证窗口、事件和状态变化。正式范围沿原 AV→AC→A2R 交付门。 | [AGE 生产 UI 路线]的原 owner |

[1063]: ../1063-ace-stdlib-linux-deferred-validation.md
[967 的 ABI owner]: 967-ace-m2-host.md
[1074]: ../1074-autoui-w3-a2r.md
[AGE 生产 UI 路线]: ../../design/strategy/age-m2-three-route-strategy.md

前两阶段只消费命令行依赖。Hello World 先接 AV 和 AC，A2R/A2C 的现有入口按可用性并行试跑。遇到后端实现缺口，由 T-05 给出真实入口、诊断和对应 owner，待原 owner 修复后复跑该路径。四路阶段收据须逐路完整。1061 保留 AV/AC 原 required，A2C 的全部公共能力齐平仍按 [1068](../1068-ace-m2b-three-backend-parity-and-aac-proof.md) 原范围验收。后续图形阶段独立记录证据，Rust FFI 之后的图形验收归原领域计划。

### 规范增量

| delta_id | add/modify/retire | docs/specs/... target | before / after rule | rationale | AC |
|---|---|---|---|---|---|
| SD-01 | add | `docs/specs/auto-test-case/ace-linux-suite.md` | 无Linux专项→ace-linux 原生环境、最小目标、11 项映射、零 WSL、Windows 交叉构建及包准入。外层交付与本机用例分开 | 独立运行与可验证隔离 | AC-01～06/09 |
| SD-02 | modify | `docs/specs/auto-test-case/module-selection.md` | 普通/PERF只按用途分→再排Linux；ace-linux为显式/不随default/all/ace，错误平台准备前拒绝 | Windows普通计划不碰Linux | AC-02/03/09 |
| SD-03 | modify | `docs/specs/auto-test-case/ace-test-policy.md` | 正式PERF隔离→性能/平台两轴；Linux性能在VM专项，WindowsPERF也不带Linux | 避免用途分离后仍跨OS | AC-02/05/09 |
| SD-04 | modify | `docs/specs/auto-ac/linux-native-platform.md` §4 | 当前唯一WSL→当前原生LinuxVM显式ace-linux；WSL旧证据仅历史，不是新渠道 | 执行用户新环境裁定 | AC-01/04/06/09 |
| SD-05 | modify | `docs/specs/stdlib/design/native-stdio.md` Linux验收 | 1041 Linux WSL运输→保AV/AC原字节/信号合同，VM原生实跑与构建准备分账 | stdout/stderr与SIGPIPE不能丢失 | AC-04/06/09 |

当前规范在review后由merge沉淀，规划不先把未交付LinuxVM结果写成已通过。GOAL-002原Linux能力声明不翻转，touched_goals=[]；这里只改变执行渠道/选择与验证组织。

## 6. 测试设计

以下均为待执行的计划内测试。Windows 隔离可独立取证，完整验收须具备 Aunix 原生执行结果。

| ID / owner_stage=work | 实际输入与入口 | 明确预期 / 关闭oracle | AC |
|---|---|---|---|
| V-01 | 静态全树+真实旧/新发现 | 首批11逐义务去向和新增扫描项完整；无重复/漏项，Windows twin独立保留，WSL专用运输退休有记录 | AC-01 |
| V-02 | 配置select/default/all/ace、ace-native/host/workspace/perf最终表达式，带--test-name原Linux名 | 所有Windows普通/PERF选择没有Linux测试；只靠导航无法加回；显式Linux组与普通组分开 | AC-02 |
| V-03 | Windows/模拟WSL/错误arch调用ace-linux和discover-only；mock所有spawn/build | 明确非零/平台错误，准备/编译/WSL/VM启动0次；只读list/预览仍可展示；每新反控≤10秒 | AC-03 |
| V-HELLO | T-05/07 按 §5.5 用最小 Auto 命令行源和已构建工具闭环 | 记录 Windows 源/tool/ABI、SCP 前后哈希、Aunix 出来的各后端 stdout/stderr/exit。删包或篡改目标/哈希时运行前具名拒绝，保 V-07 门 | AC-03/06/07 |
| V-04 | Windows模块的真实发现与受影响普通正确性入口；bareCargo入口检查 | 两旧Linux模块不在普通target下，无WSL可达链；独立ELF-03 Windows twin按原exit7/bytes判决；Linux条件排除不记PASS | AC-02/05 |
| V-05 | LinuxVM原生完整ace-linux，原11迁移义务+增量项；追踪测试/helper实际argv与路径 | case假设当前已在Linux，直接执行本地程序与OS调用；无WSL/发行版/Windows路径运输依赖，全部实际终态/双流/exit/signal/文件mode/ledger/缓存拒绝完整；mock不代真实OS结果 | AC-04/06 |
| V-06 | 真失控Linux进程/子进程，原截止与SIGPIPE断管 | 受控typed infra/超时，精确清理无残留；正常邻例通过，pipe信号13原样观测 | AC-04/06 |
| V-07 | 移除/改hash预构建runner、污染ELF/COFF/ABI、缺工具 | 准备/准入具名拒绝，不lazy编译、不调用WSL、不借原件/缓存假PASS；新控制≤10秒 | AC-03/04 |
| V-08 | Windows普通/PERF与Linux组的实际package/namespace集合、各自当前配置 | 选择守恒与排除明确；旧Windows功能未丢，Linux性能不回流Windowsace-perf；计时/首次红/NOT_RUN分列 | AC-01/02/05/07 |

治理负控复用 `scripts/tests/test_fixed_groups.py`：漏NOT linux、将ace-linux加进ace/all、漏package、Windows准入发生在build之后、--test-name绕过、WSL环境被误认nativeLinux、缺runner后fallback编译，各应可辨拒绝；检查配置时不得启动真实WSL。实际Windows零WSL另核受影响进程命令/可达源码，不用“没安装WSL所以失败”冒隔离。

T-05/07 交可复跑的 Windows 构建、SCP 和 Aunix 本机执行说明。预构建包消费同一 `ace-linux` 目标集合，Aunix 输出到登记的本机目录。输出记录系统/内核/架构、源与依赖、工具、profile、输入、真实选中和已运行数、断言、耗时及进程清理。回传摘要并核 SHA-256。

本计划最终门选择 `infra-fixed`及必要新增平台/执行helper治理，Windows受影响原组（native/共享配置消费者按真实改动选），Linux只显式ace-linux；不因新增分组在本机跑Linux测试，也不附加全量ace-perf。正式package/过滤变化用真实发现核全集，无新正式语义时不重跑一小时压力套件。编译/准备与测试、等待、发现、清理时间分列。现有普通工具若仍release，由1060/本包owner先交source-bound debug准备切片，不在验证时回退release；不等1060整包结案。

## 7. 验收标准

| 状态 | AC | owner_stage | 明确验收条件 | 验证 / 任务 |
|---|---|---|---|---|
| [x] | AC-01 | work | 已扫描真实Linux/WSL触面；首批11+增量义务逐项迁移/退休/Windows腿对照完整，无静默删例 | V-01/08，T-01/04 |
| [x] | AC-02 | work | 普通/ace聚合/all/PERF及命名导航不选择Linux专项，Windows普通/bare入口零WSL可达执行 | V-02/04/08，T-02/06 |
| [x] | AC-03 | work | ace-linux错误平台/WSL环境在准备前拒绝；缺/过期runner不lazy构建；list预览可用；新增反控≤10秒 | V-03/07，T-02/05/06 |
| [x] | AC-04 | work | case直接以当前真实Linux为前提，无WSL发行版/Windows路径/远程启动包装；VM原生ELF/AV、真实双流/NUL/exit/signal、syscall/mmap/缓存/恢复/准入/取消/进程清理义务不弱化 | V-05～07、§5.3.1，T-03/04/07 |
| [x] | AC-05 | work | Windows twin原义务通过、普通功能与原PERF非Linux集合保持，条件/源/金样不误删，1060可按新Windows选择复测 | V-04/08，T-04/06 |
| [x] | AC-06 | work | Aunix 原生 Hello 四路按 §5.5 逐路留证，完整 ace-linux 实跑覆盖原全部义务及正反控。环境、工具、来源、时长和清理可核，NOT_RUN 不计通过 | V-HELLO、V-05/06，T-05/07 |
| [x] | AC-07 | work | 会话报告实际模块/准备/执行/清理/等待时间、原迁移与新增case内容和时间；跨VM材料有owner/路径/hash及回收清单 | V-08，T-01～07 |
| [x] | AC-08 | review | 同实施树独立复核全AC、过滤/准入/零WSL、11断言去向、VM真实证据、所有缺口与Spec delta；绑定 r4 及冻结提交 | T-08 |
| [x] | AC-09 | merge | SD-01～05落canonical、归档，普通与VM各自门证据有效；全路径材料对账/guard清理，WSL旧渠道文字被明确取代 | T-09 |

### 7.1 r4 冻结提交验证

冻结提交 73e454f50a3b55b8ad98340f296aa46373e14722。Windows Rust 1.98.0 与 Zig 0.15.1 构建 x86_64-unknown-linux-musl 调试包。Aunix 为 VMware 原生 x86-64 NixOS 26.05、内核 6.18.57，使用 Python 3.13.15 和 GNU ld 2.46。AC freestanding ELF 保留 sysv-x64/priv-i32-bool-v1。两端 manifest SHA-256 均为 86a610e35f97e12e3e5ef10c16eb87f828b3f0551347470d3baadec4179dc6ba，Aunix 校验清单与每个文件摘要、ELF 结构。Hello 源 SHA-256 为 b29d31de6b066fec63858623e53343cf9eb66d0353188ad281a55f74cf192721。

- 全树跟踪源码和测试配置对 wsl.exe、wslpath、AC1040_WSL_DISTRO 零命中。ACE 真实 Linux 执行义务归专项的 11 个身份。ace-abi、aac-bridge 的 Linux 标签是目标或描述符错配负控，native cache_tier 是跨轴拒绝。ace-av-core 的原生 OS provider 和 runner 属于专项依赖。非 ACE 的 auto-tool-execution Unix 生命周期、fd、信号由其固定组及原生 Unix owner 承接，保留 Windows 单独腿。auto-cache 文件后缀是跨平台共同 oracle，auto-test-case 非支持目标拒绝保留。初扫摘要 linux-surface.txt 的 SHA-256 为 b640d52ce86e50acc88b2bee8c9ee3871e2578119d91282fe73f56b4c01401df。
- Windows 显式 ace-linux 的运行、发现、准备均在任何专项准备前退出 2，耗时 0.287/0.178/0.170 秒，静态预览正常。默认/all/ace 不引入专项，普通和 PERF 保持自身选择并排除 Linux 根/嵌套 namespace，带原 Linux 用例名的导航无法加回。
- Windows infra-fixed 重放 102/102，执行 14.940 秒、外层 15.311 秒。首跑为 9 个子进程空 Git 配置值丢失错误和 1 个原性能断言误纳新显式专项。性能断言已修，重放仅在本地命令中清空注入的 Git 配置计数。新增治理反控分别为 alias/default/all 拒绝 0.046783 秒、命名导航隔离 0.015889 秒、错宿主准备前拒绝 0.211203 秒。报告 SHA-256 b0ce43849f432dcb58a832278e16bf02d5317f74773861b4394198a1fb854761。
- Windows PE twin 实际 Nextest 1/1，命名过滤排除 277，构建 52.18 秒，实跑 0.439 秒，Nextest 合计 0.445 秒。校验 PE magic、exit 7、原始字节 twin 加 LF 与空 stderr。日志 SHA-256 6c8b33893fd08534a3c552fe522b3ea455ce3f8689138cc0b46d402ba7ebaf74。
- Windows 冻结提交正式 cargo t ace-native --discover-only 通过，Windows 正常组选中 439、实跑 0，独立 ace-native::linux target 实际列出 0 项，Windows twin 正常选中 1。外层 57.658 秒，专项工具准备 0，无用例运行。发现报告 SHA-256 c367e38e0e2d8c948ad1731dabd6ba21969a31b72f1ff2d7599703618a05bfe5。PLAN-1060 已归档，可消费这份冻结的非 Linux 选择收据。
- 冻结包 Windows 各命令合计 161.511 秒，其中 AV 54.848 秒、AC/AV 前门 10.480 秒、A2X worker 7.086 秒、Linux 专项目标 85.341 秒。SCP 4.393 秒。实际链接器 SHA-256 aec89023ac8e374bdbc4127c6d531c72c0d2988d186aa40acd2eb95287c6fb60，其解释器与动态库来自 Aunix 原有 Nix 闭包。Nextest 0.9.136 通过 Nix 放在材料根的 out-link，其系统包缓存由 Nix 管理。
- Aunix Hello 合计 exit 1，墙钟 0.447 秒。AV、AC、A2R 均 exit 0、stdout hex 48656c6c6f2c20776f726c64210a、stderr 空，耗时 0.001742/0.000740/0.000714 秒，AV guest 值 0、退出资源零残留。A2C daily-emit-c 返回 2，诊断 a2x.domain，正式 language profile 不受支持。相同 void 源交给旧 text/core profile 也在 frontend 以 source.unsupported 拒绝。该路无 C/ELF 产物和本机运行结果，标 NOT_RUN。Hello 回传收据 SHA-256 6dc335fbe6b588a2b07a2946fb23c43fbec6cde7589afb8777835f914da6e641。
- Aunix 专项冻结包 exit 0，发现 11、执行 11、忽略 0。发现 0.000898 秒，实跑墙钟合计 3.980 秒，外层 4.368 秒。工作目录为空并已回收，收尾 SSH 进程表无本计划执行进程，Windows Job 资源项记 UNOBSERVED。本机 Nextest 将跨建 archive 元数据中的路径映射到 Aunix 实体，用相同表达式真实发现 11 项，与清单及 libtest 集合逐名一致。专项回传收据 SHA-256 837ffeb3aaa6b74e95d9616b9fb7481b242cde679c90005fac00e21df6e1bf98，Nextest 发现 SHA-256 3a5c3df7434d4d2012b2ff6dbea5b9de8d9fc8f02c53e1e65d270de3f4ed9567。
- 第一轮 AV Hello 因成功路径仍等待整个 watchdog 而超时，发送完成信号后重放绿。专项首轮 3/11，八条 ELF 腿误入 Windows Job 捕获器，切回原生受管进程组后重放绿。11 项的义务按以下实跑和 Windows PE twin 闭合，旧发行版 oracle 以准入反控替代。正式 PERF 压力套件仍由原入口和原 owner 执行。

| Aunix 用例身份后缀 | Oracle | 调试档墙钟（秒） | 终态 |
|---|---|---:|---|
| out01_ac_linux_elf_bytes_and_audit | 静态 ELF 与双流原始字节 | 0.29065 | PASS |
| out01_av_linux_runner_bytes_nul_both_streams | 双流 UTF-8/NUL/emoji、kind 2、guest 20、资源退出 | 0.31550 | PASS |
| out04_ac_linux_sigpipe_default_disposition | 72 KB 输出断管与原生信号 13 | 0.26236 | PASS |
| elf00_linux_argv_admission | 相对路径、缺失和不可执行拒绝 | 0.00222 | PASS |
| elf01_linux_elf_real_run_bytes_and_exit | 真实 ELF、双流 UTF-8/NUL、exit 42、静态依赖 | 0.23882 | PASS |
| elf02_syscall_fourth_arg_openat_mode_and_errno_classification | openat 第四参、mode 0640、文件内容、errno | 0.16780 | PASS |
| elf03_cross_target_cache_identity_and_restore_admission | 同源 ELF exit 7、A09 恢复、错轴和 COFF 拒绝 | 0.18941 | PASS |
| elf04_undefined_external_symbol_link_red_control | 真实链接拒绝未定义 memcpy | 0.02999 | PASS |
| elf05_av_linux_same_sources_cancel_and_caps | AV 原生 console、mmap、文件/errno、取消和输出边界 | 0.58958 | PASS |
| elf06_linux_deadline_targeted_cleanup | 1500 ms 截止终止自有父子进程，独立邻居保持运行 | 1.68285 | PASS |
| vmem_ac_linux_anonymous_region_lifecycle | AC 原生 mmap/munmap、页粒度、借用与释放 | 0.21079 | PASS |

| 产物准入反控 | 墙钟（秒） | 终态 |
|---|---:|---|
| stale-revision | 0.23675 | exit 2，结果目录未创建 |
| missing-runner | 0.48486 | exit 2，结果目录未创建 |
| modified-runner | 0.47704 | exit 2，结果目录未创建 |
| wrong-elf | 0.52535 | exit 2，结果目录未创建 |
| missing-linker | 0.51447 | exit 2，结果目录未创建 |

反控分别使过期修订、缺失 runner、篡改 runner、重签后的错误 ELF 和缺失链接器具名失败。回传收据 SHA-256 b875a0be2ad96e822895f5f549456f43ce7d4d639c09b9e18f3e101c476b2675。

### 7.2 复跑命令

Windows 在冻结的专用工作树指定一个材料根下的新目录。链接器输入是 Aunix 本机 GNU 风格的 ELF 链接器文件。

```powershell
python scripts/prepare_ace_linux.py --out D:/autostack/plan-artifacts/plan-1061/bundle-r1 --zig D:/soft/zig/zig.exe --elf-linker D:/autostack/plan-artifacts/plan-1061/elf-linker
scp -r D:/autostack/plan-artifacts/plan-1061/bundle-r1 visus@192.168.29.131:/home/visus/plan-artifacts/plan-1061/
```

Aunix 使用 Python 3.11+，以 Windows 打包输出填写源码修订和清单 SHA-256，结果目录必须新建。具备源码检出的原生 Linux 也可运行 cargo t ace-linux，传入 --linux-bundle、--linux-revision、--linux-manifest-sha256 和 --out，可额外传 --discover-only。

```sh
scope=/home/visus/plan-artifacts/plan-1061
bundle="$scope/bundle-r1"
sha256sum "$bundle/manifest.json"
python3 "$bundle/ace_linux_suite.py" --bundle "$bundle" --revision "$revision" --manifest-sha256 "$manifest_sha" --out "$scope/formal-hello" --stage hello
python3 "$bundle/ace_linux_suite.py" --bundle "$bundle" --revision "$revision" --manifest-sha256 "$manifest_sha" --out "$scope/formal-tests" --stage tests
```

### 7.3 A2C 回交后冻结复跑

A2C Linux 控制台阶段合入 master 的提交为 5e814f8d6cf2f3610815e1511df9217b69a870e8。PLAN-1061 在该提交之后冻结于 ee8be20954ba739a6311860a43eb834831ed101e。原实现和规范候选变基 patch 等价。Windows 组准备首次失败于新 Linux 正式依赖尚未写入根 Cargo.lock，实测离线解析只在 ace-native 加入已存在的 auto-tool-execution 依赖。提交这一行后重新交叉构建最终包。Aunix 首次传输因 Windows E: 盘满、VMware 磁盘待重试而中断，恢复后重新 SCP。

- 最终包命令合计 60.194 秒，SCP 5.757 秒。Windows/Aunix 清单 SHA-256 一致，均为 5ca5a8f7bcea74ff0fa9a48018ea0e402eb16f7729450a02c2c0c729f24046fe。源 SHA-256 b29d31de6b066fec63858623e53343cf9eb66d0353188ad281a55f74cf192721。A2C 生成清单 002958f0aa11bb390d8fc283965d7ef89b42be4bd9802fb0033ddefad6328553，静态 x86-64 ELF 4d4213d466835e876eb61dd9e7a3fc2038c525d6406b5f0aa4451fb14ead9fef。
- Aunix 四路 PASS，AV/AC/A2R/A2C 实跑分别 0.007866/0.003060/0.001827/0.000710 秒，合计墙钟 0.708970 秒。每路退出 0、stderr 空，stdout 均为 48656c6c6f2c20776f726c64210a，AV guest 返回 0。两端收据 SHA-256 98ebecfe6c72ed1c23c1fc4788dc08223aca3763ebb240a542fa1ca32e1a799d。
- Aunix 原生 Nextest 0.9.136 针对最终交付的测试 ELF 用固定表达式发现 11 项，逐名匹配清单及 libtest，SHA-256 9f9859c438ab576a6071319791297f261de89ee5bd8c1421915b6d9a779fac7c。libtest 发现 0.001484 秒，11/11 实跑合计 4.548854 秒，外层墙钟 5.327844 秒。收据 SHA-256 c6031a5103b89ec8da60727d4779983400c8a144ed29e70ddd0f0d1e3951c1dc。工作目录为零残留并已回收，当前 SSH 进程表无本计划运行进程。
- 最终包复压 5 个准入反控，依次旧修订、缺 runner、改 runner、错 ELF、缺 linker。均退出 2 并在创建执行目录前拒绝，耗时 0.181/0.526/0.507/0.542/0.464 秒，收据 SHA-256 ef012781195cc9f3dbce701b9b8f86ce3eee6b8144fad113a13e5ab52f56b90a。
- Windows 重新执行 infra-fixed 102/102，收据 SHA-256 43a09ac281ec9eead322bc36f6aaeabe04c0c816a6eeabee99df4c11db934e60。根 lock 补充后静态选择矩阵 default/all/ace/ace-native/ace-host/ace-perf 守恒，组级源码扫描无 Windows WSL 启动或路径运输。Windows ace-native 完整组另记。

| 最终 Aunix 用例身份后缀 | 墙钟（秒） | 终态 |
|---|---:|---|
| out01_ac_linux_elf_bytes_and_audit | 0.296187 | PASS |
| out01_av_linux_runner_bytes_nul_both_streams | 0.220030 | PASS |
| out04_ac_linux_sigpipe_default_disposition | 0.349201 | PASS |
| elf00_linux_argv_admission | 0.003505 | PASS |
| elf01_linux_elf_real_run_bytes_and_exit | 0.186048 | PASS |
| elf02_syscall_fourth_arg_openat_mode_and_errno_classification | 0.290700 | PASS |
| elf03_cross_target_cache_identity_and_restore_admission | 0.330646 | PASS |
| elf04_undefined_external_symbol_link_red_control | 0.034434 | PASS |
| elf05_av_linux_same_sources_cancel_and_caps | 0.727800 | PASS |
| elf06_linux_deadline_targeted_cleanup | 1.808869 | PASS |
| vmem_ac_linux_anonymous_region_lifecycle | 0.301435 | PASS |

### 7.4 最终冻结门

Windows 完整组首轮 451 执行、448 PASS，PE twin 已通过。恢复 Win32 console lane 的具名 Unit 返回边界，把控制台 Unit 能力的签名、slot、调用与返回一致限定到 System V ELF。中间编译发现两处签名调用点需同传调用约定，已修复。最终冻结提交 a882704f35305f7764fc55e4631bec8451424a8a。补齐后的 Windows 根锁与冻结 Cargo/ACE 锁均参与准备。

- 最终 Aunix 包准备命令合计 65.103 秒，SCP 3.977 秒，清单 SHA-256 8d53e8e4a9d3c8299dd75b5aa78b9d5f0025b94edd1e060093ab6309d257d094。A2C ELF SHA-256 93d353e5a7d4d71a8595d68563694db6ffca7fae409403bc9c4f93f2a2f570da，A2C fileset 002958f0aa11bb390d8fc283965d7ef89b42be4bd9802fb0033ddefad6328553。同源四路退出 0、stdout 14 字节一致、stderr 空。实跑 AV/AC/A2R/A2C 0.001241/0.000276/0.000492/0.000437 秒，外层 0.426445 秒，收据 fc5957d46ed4761bb758ef125ca8c220cb6482025b7526e67eda59a21ed056f3。
- Linux 原生固定组发现 0.001131 秒，11/11 实跑 3.497936 秒，外层 3.892448 秒，执行收据 0857268e32b76f190f09b65693656f8073a5614f21f6aeba1e7ad801950a91a6，真实 Nextest 逐名复核 79741009a79247c2269b7784aecde637c7cee7e99de46adee0d15095a3ccef67。5 个产物准入反控 0.168/0.522/0.553/0.578/0.755 秒，收据 82d2536cf1f5f553cfe3e370779dc869e29f1dabb7ef25e2e398a0503ed1d5c5。VM 工作目录零残留。
- Windows `cargo t infra-fixed` 102/102，收据 de731957bb193785d2d51f936490414a5d52ec4bf12c93810713326384b21281。Windows `cargo t ace-native` 冻结工具准备 58.356 秒，发现调用 4.818 秒、执行调用 85.911 秒。发现 470，实跑 451，通过 448，原配置排除 19。Linux 启用 0 项，原 PE twin 与 Win32 console Unit 边界均通过。发现 SHA-256 efc6e0e7d69133002754e14320e5d62ab489b805b23c0363f4ade45e7e31d974，执行 SHA-256 f885e3914672cf14edce8858002fcb6adc4b59e216a8e8ef7c158c3a4fd5db2d。
- Windows native 完整组保留原 FAIL。调度器递归标量 case 在并行时一次 Deadline，在同一冻结 archive 中隔离重放通过，收据 26e9e089bfc2bb76e8a4f29c64ef9ebd80fd1c3f9e81f21bccc362d2387d8a7a，未变更时限。其余两项既有 PE 导入审计失败分别是 OUT-01 console 和 1067 scheduler 候选。在当前主分支基线 1dba82f76b 独立复现两例同一符号，控制台与调度器收据分别为 aa5b2cf69218ba42604499b70c492f1e48bf9db450dcd1dc7f813fb7061c9dbb、6720a0eeeb0e830aaadc976d35fa4a54eb4cf933299785854db52003278bcb3c。两例均报 `GetEnvironmentVariableA`，归因见 D-1142-05。两个导入审计的代码和文本诊断运行库未修改。Win32 Unit 回归已关闭。
- 最后一次 Windows 工具准备、临时文件和调度候选输出都显式归本计划材料根。第一次完整组的通用调度用例使用原 PLAN-1067 的候选暂存目录，目录创建于 2026-11-17，目前为空。系统临时的旧 wrapper 路径没有本计划残留，旧候选目录归原 owner。

## 8. 执行步骤

执行环境有原生 TODO 能力时，开工前登记下列任务 ID。

- [x] T-01 冻结源码、VM 和工具链。
  - owner_stage `work`。依赖已交付的 1040/1041。冻结原 11 身份和断言，扫描 Linux/WSL/Unix/脚本/Case/helper/配置可达面。登记唯一 Windows 实施树和 Aunix 材料路径，核 1060 写窗。
  - 从现有 stdout、AV/native 和 A2R/A2C 入口选择共享 Hello 源，观察最小目标的工具和依赖边界。首个可实施目标为 Windows 构建并上传 AV/AC 所需工具。V-01/08，AC-01/07。

- [x] T-02 隔离 ace-linux 的选择和准入。
  - owner_stage `work`。依赖 T-01。通过 `test-groups.toml`、`fixed-tests.py`、native Cargo 和 conformance 测试隔离 Linux 专项与普通/PERF/alias，拟新增 `native/tests/linux.rs` 作为独立目标。Windows、WSL 和错架构的执行及发现请求在准备前拒绝。V-02/03/04，AC-02/03。

- [x] T-03 接 Linux 本地执行。
  - owner_stage `work`。依赖 T-01。修改 `native/src/linux_exec.rs` 及测试 helper，按 §5.3.1 直接使用本机 argv、路径、双流、退出码、信号和进程组，处理截止后的精确清理。退役 WSL 运输与盘符转换，保持 guest ABI。V-05～07，AC-04。

- [x] T-04 迁移原 1040/1041 用例。
  - owner_stage `work`。依赖 T-02/03。逐 §5.1 迁入最小 Linux 目标，核扫描增量及实际 owner。ELF-03 拆 Windows twin 与 Linux/格式拒绝，ELF-00 转为原生 VM 准入反控，ELF-06 验本机后代清理。保持原规模、错误、字节和 oracle。V-01/04～08，AC-01/04/05。

- [x] T-05 交 Windows 交叉构建和交付入口。
  - owner_stage `work`。依赖 T-01/03，接 T-02 的目标选择。冻结 Windows 构建、SCP、清单校验和 VM 本机执行方式。先交 Hello 需要的真实 ACE 工具、后端产物及最小 fixture，再补完整测试二进制、runner 和所需工具。去除测试内 Cargo 准备，无隐式 release。
  - 核 `toolchains.json`、`prepare_tools.py` 或现有显式准备接点，以及 `output_admission.py`、Linux 驱动/计量和输出路径。登记两端材料和回收方式。V-03/05/07、V-HELLO，AC-03/06/07。

- [x] T-06 验证 Windows 隔离。
  - owner_stage `work`。依赖 T-02/04/05 各自的 Windows 可验部分。运行 `infra-fixed` 及受影响原组的实际发现、Windows twin 和配置负控。普通入口达成 0 Linux 选择、0 WSL 启动和准备前拒绝。向 1060 交冻结配置及非 Linux 集合。V-02～04/08，AC-02/03/05/07。

- [x] T-07 在 Aunix 实跑 Hello 与完整专组。
  - owner_stage `work`。首验依赖 T-05 的 Hello 子阶段，完成组验收依赖 T-02～05 和真实 VM。先跑 §5.5 的四路 Hello，逐路记录证据，再完整执行原用例及增量。重放双流、UTF-8/NUL、信号、取消与清理；记录每例耗时和原生进程，保留新增反控 10 秒门。回传摘要、哈希和 Windows 边界核对。V-05～08、V-HELLO，AC-04/06/07。

- [x] T-08 独立复审。
  - owner_stage `review`。依赖 T-01～07。复核冻结提交与 r4 合同、原 11 项义务去向、真实 VM 证据、过滤与零 WSL。追 §5.3.1 的本机执行路径，查遗漏、延后、变通、告警、格式和 Spec 增量。新增用例超 10 秒或缺计时判 needs_fix。AC-08。

- [x] T-09 合入并归档。
  - owner_stage `merge`。依赖 T-08 pass。按冻结身份复用 Windows/VM 证据，变化面按需复验。沉淀规范、归档、对账实际材料并按仓规清理。保留 Linux 专项执行入口与 Windows 普通入口隔离。AC-09。

## 9. 复审记录

2026-12-01 规划交接，`stage: new`，`PLAN-1061 r4`，`outcome: pass`，`next: work / T-01`。修订 T-01/02/05/07 的构建、选择与运行合同，补 V-HELLO，并明确 AC-06/07 与 SD-01 的证据。原任务 ID、状态和进度保留。此次检查限计划静态核验，未实施或运行计划内用例。

2026-11-15 STD-LINUX-POLICY 静态核验：18份设计/计划717处本地链接有效；11份原计划115项任务的ID/勾选/状态/进度与原依赖保持，974仅T-08正文收紧默认transport来源，另增1063为drafting 0/8。新1063可达139份计划无缺失/环，不为能力建设增加反向依赖；章节、围栏与表格列宽检查通过，git diff --check退出0。仅规划静态结果，非独立实现review或产品PASS；本轮未改产品代码/测试配置、未构建/执行Windows或Linux测试，canonical Specs与归档历史未改。

2026-11-15 stage:new / r3：衔接1063未来完整标准库Linux验证，保持本包环境隔离/首批11身份/VM实际验收归属及原9任务。当前不运行Linux，Windows隔离可继续；未实施/测试，本修订不冒原生Linux入口已交。

2026-11-14起草交接：`stage: new` / `PLAN-1061 r1` / `outcome: pass`（规划可交接）/ `next: work`（本合同确认后T-01）。已静态核对旧8+3测试、普通include、WSLhelper和test内Cargo构建，明确Windows/普通PERF排除、LinuxVM前置准入、11义务映射及WSL运输退休/Windows twin分工。未改产品源码/测试配置，未启动WSL、Linux程序、编译或完整测试；本计划所有任务尚未完成。

2026-11-14 r2设计确认：用户进一步确认，显式调用WSL的用例应改成“假设我们在Linux环境中”测试。新增§5.3.1列明直接本地执行、Linux路径、信号/进程清理、外层准备及原WSL环境反控退休的逐项规则；更新T-03/T-08、AC-04/08、V-05与SD-01，原9任务/11身份与0完成状态保留。设计方向已确认，不再为相同环境改写方向重复索取确认；本次仅更新合同，未将其记作源码实现或VM验证。`stage: new | plan_revision: 2 | outcome: pass | next: work`。

2026-12-01 | stage: work | plan_id: PLAN-1061 | plan_revision: r4 | outcome: blocked | worktree: D:/autostack/.wt/lang-1061/auto-lang | branch: plan-1061-dev | base: de357f06d08c383083c1e1ceb9c2e54b50bf3dd0 | code_commit: 73e454f50a3b55b8ad98340f296aa46373e14722 | dependency: auto-down 456c86ac886f9781e56f6153ce9aa41cd59e5c8e | task_ids: T-01/02/03/04/06 | evidence: §7.1 | blocker: PLAN-1068 A2C 普通语言 CLI 缺口 | next: PLAN-1068 -> V-HELLO 重放。

2026-12-01 | stage: goal | plan_id: PLAN-1061 | plan_revision: r4 | round: 1 | from: work | to: work | status: executing | outcome: blocked | worktree: D:/autostack/.wt/lang-1061/auto-lang | commit: 73e454f50a3b55b8ad98340f296aa46373e14722 | next: PLAN-1068 交付 A2C 后复跑。

2026-12-01 | stage: goal | plan_id: PLAN-1061 | plan_revision: r4 | round: 2 | from: work | to: work | status: executing | outcome: waiting | worktree: D:/autostack/.wt/lang-1061/auto-lang | commit: 73e454f50a3b55b8ad98340f296aa46373e14722 | next: PLAN-1068 交付 A2C 后复跑。master 与 plan-1068-dev 的 C 控制台入口仍缺 language，Aunix 冻结清单及收据 SHA-256 一致。

2026-12-01 | stage: goal | plan_id: PLAN-1061 | plan_revision: r4 | round: 3 | from: work | to: work | status: executing | outcome: blocked | worktree: D:/autostack/.wt/lang-1061/auto-lang | commit: 73e454f50a3b55b8ad98340f296aa46373e14722 | next: PLAN-1068 T-06 回交可用 A2C Linux Hello。已连续三轮核到同一依赖，master 与 plan-1068-dev 的 C 入口仍拒绝 language，Aunix 未有 A2C ELF，已有冻结收据摘要一致。

2026-12-01 | stage: review | plan_id: PLAN-1061 | plan_revision: r4 | reviewed_commit: a882704f35305f7764fc55e4631bec8451424a8a | outcome: pass | next: merge。以同一实施会话内单独验收方式复核 AC-01～08、30 路径源码差量、真实 Windows/VM 门与全部原 11 条义务。固定组 Linux 选择、Win32 原能力边界与 PE twin 均通过。保留两项 Windows PE 审计的既有 FAIL，真实基线比对完成，归 D-1142-05。未发现需延期的本计划义务。SD-01～05 的候选在同一冻结 Git 提交，Spec delta 和链接核验通过，legacy ledger 无写入。

2026-12-01 | stage: merge | plan_id: PLAN-1061 | plan_revision: r4 | prepared: a882704f35305f7764fc55e4631bec8451424a8a | landed: fe69331f3c3c5f3fcf10b69ea8152d08bd74b70a | canonical_verified: SD-01～05。master 从 9078b2b021b888dd423b57cef4eddc7923cebde7 线性快进。由冻结验收提交重放到新增并发文档后，变基逐补丁等价，30 个交付路径字节一致，五份 Spec 本地与 Git blob 一致。归档本文件，材料清理及批量到期对账另记。

2026-12-01 | stage: merge | plan_id: PLAN-1061 | archive_commit: fc826ecc7f5879c5222cdf693deba594b7ff30ea | cleaned: Windows 材料 19298 文件/1823524837 字节，Aunix 材料 313 文件/3070762651 字节（1 个链接，仅清理 scope 内链接项）。auto-lang/auto-down 两实施树 guard clean，分别 81500/1333 文件、32269529489/27162750 字节，已移除。计划分支、组目录、两端材料路径均已核实不存在。首次 Windows 候选的旧 1067 目录已对账为空，由原 owner 持有。Nix 共享包闭包及 Aunix VM 仍在原位置。本次归档 1061 和 1068 的控制台阶段均未触发全仓批量回归。上次收据 covered_commit e0b30945bc7c5ed9f71bac2b5b857d4d962ee347，此后 1097、1108、1172、1061 无十倍编号计划交付，未完成跨计划路线里程碑。

## 10. 待澄清事项

用户 2026-12-01 裁定按现有计划把 A2C 缺口交给 [PLAN-1068 T-06](../1068-ace-m2b-three-backend-parity-and-aac-proof.md)，修复后恢复本计划 V-HELLO。解除条件为同一 linux_hello.at 从正式 A2C 入口生成 C，由 Windows 目标工具链交叉构建，在 Aunix 真 ELF 运行后得到 stdout 为 Hello, world! 加单个 LF、空 stderr、exit 0。该条件已在 §7.3 闭合，证据随本计划归档。


T-01 重核已知 Aunix 实例与可写材料路径，冻结 Rust/链接器/Cargo 依赖锁、实际应用的目标 ABI 与必要 Linux 工具清单。T-05 根据真实最小产物验证预构建组执行方式，确认发现、选择与产物来源判别。若某条 Hello 路径或原用例需要尚未支持的目标能力，登记实际诊断、缺口与 owner，保留其待验身份。
