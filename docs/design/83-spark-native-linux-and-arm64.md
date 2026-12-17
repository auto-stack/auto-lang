# Design 83 · DGX Spark 原生 Linux 开发与 ARM64 支持

2026-12-18 · r2 · 已批准立项，待实施。承接 [v0.6 M3.5](../roadmap-v0.6.md#v06-m35) 与 [Design 78](78-v06-aace-and-product-architecture.md#m35-hosts)。[交付路线](strategy/v06-m35-delivery-roadmap.md)维护依赖与进度，[执行指南](../guides/m35-spark-execution.md)说明首次接手方法。

<a id="scope"></a>

## 1. 交付目标和边界

让开发者在 Spark 上从干净源码原生编译、调试、运行 AutoLang、AutoUI、AutoMan 和 Linux 应用，日常修改在本机完成反馈。让 Aunix 普通用户安装预编译应用、打开文件、输入中文、保存、更新与回退。两条路径复用同源业务和独立预期，分别保留平台证据。

- **M3** 继续交付首代 x86-64 Aunix、Windows 与 x86-64 Linux 语言矩阵。M3.5 可分阶段接手工作；原路径在替代方案通过同版验收之前一直可用。Aunix 保留早期冒烟、集成和最终验收，避免把兼容问题全部推到最后。
- **M3.5** 独立签收 ARM64 Linux 开发平台、AV/直接 AC/A2R、原生图形与应用、Spark 到 x86-64 的交付。无需先完成 ARM64 版 Aunix ISO、AC 桌面发布、AAC 自举认证或 ROS2 板卡认证。M3、M4 的起止不加整波等待。具体消费者须等到所用能力有证据。正式 v0.6 联验纳入 M3.5 的范围。
- **现状**　用户报告 Spark 为 128 GB、4 TB、Ubuntu 系、X11 已可用。以 [NVIDIA 硬件说明](https://docs.nvidia.com/dgx/dgx-spark/hardware.html)、[DGX OS 说明](https://docs.nvidia.com/dgx/dgx-spark/dgx-os.html)为背景。S0 记录机器实值、软件版本和已采用补丁。CPU 和 GPU 共用内存，编译速度、并发上限和可用磁盘尚未实测。80%～90% 的日常工作迁移是目标，按可比任务的实际执行次数与机器时间分别追踪，不作为既成收益。

| 环境 | 建议的主要工作 | 必须单独证明的事情 |
|---|---|---|
| Windows x64 MSVC | Windows 产品及工具验证，保留已验证的 x86-64 Linux 交叉制备 | PE、Win64 ABI、Windows 输入和回归。Windows 不执行 Linux 或 WSL 测试 |
| Spark ARM64 Ubuntu 系 | 原生构建、调试、固定组、真实 X11 输入、开发包、图形与媒体 | 工具和进程确为 AArch64。AV 执行、A2R 实编、直接 AC 机器码各自可证。周期性重负载独占 |
| Spark → x86-64 | 分别制备语言和桌面运行物 | 宿主工具、目标 sysroot、链接器、运行库和包清单逐一绑定。目标执行交 x86-64 |
| Aunix x86-64 NixOS / COSMIC Wayland | 目标冒烟、安装、系统替换、升级和恢复 | 无开发工具、只读包、实际 Wayland、普通账户、Nix 装配、真实系统代际。ISO 仍走发行仓 |

<a id="identity"></a>

## 2. 目标身份与兼容迁移

一次构建至少分清三件事。构建机执行哪个工具，生成的程序面向什么目标，验收机实际执行了什么。编译器、proc macro、build.rs、测试父进程和代码生成工具按宿主身份选取。目标对象、静态库、动态库和客户端按输出目标选取。平台能力不能通过目录名或当前 CPU 推断。

| 身份 | 必须保存和核对的事实 |
|---|---|
| 输入 | 仓、提交、工作树状态、依赖仓与锁、suite/case/check、主源和同工程模块、预期与能力 |
| 构建 | 宿主三元组、工具版本与摘要、目标 OS/CPU/ABI、编译参数与特性、链接器与 sysroot、运行库和 provider |
| 产物 | 格式、字节序、机器类型、入口、装载方式、解释器/动态依赖、运行时策略、各层缓存身份与文件摘要 |
| 运行 | 实际主机 CPU/内核/页大小/发行版、进程身份、窗口协议、渲染适配器、业务事件与退出、清理 |

**初始目标集合**　保留 `x86_64-pc-windows-msvc`，保留 AC 历史 `x86_64-unknown-linux-gnu` 的目标标记和其现有静态运行策略。Aunix 语言包沿用现有 x86-64 musl 约束，桌面包沿用 `x86_64-unknown-linux-gnu.2.42` 与实际依赖。Spark 宿主和首批开发包优先 `aarch64-unknown-linux-gnu`，参见 [Rust 原生工具支持](https://doc.rust-lang.org/stable/rustc/platform-support/aarch64-unknown-linux-gnu.html)。AArch64 静态 freestanding AC 和 GNU 动态应用的装载与库要求分列。额外 musl 或 GNU 版本须按实际支持登记。目标名、私有调用约定、C ABI 和运行库策略各自有明确映射。

**写入和恢复**　同架构不同 ABI、同 OS 不同架构、宿主与目标互换、陈旧运行库均须有负控。不能通过仅改 manifest 或扩充字符串白名单使异构文件通过。旧缓存保留原键或按既有版本规则失效并重建。共享的纯前端事实按真实输入复用。只有目标相关层才因目标变化失效。失败的候选不得覆盖仍有效的旧包。

<a id="host"></a>

## 3. 先打通原生开发闭环

### 3.1 工作区、工具与测试

基面 `b18d7d97e5` 已使用根 Cargo 工作区。核本机同组路径依赖、大小写、可执行权限、原生工具后缀与目标目录。保留 [固定组](../../scripts/test-groups.toml)对样本、资源预算和条件排除的定义。旧 `ace-linux` 只消费为 x86-64 制备的包。在 Spark 建显式原生入口，先交可独立运行的小组合，再按真实能力扩大。Linux 原生入口要在加载 x86 工具或启动子进程前验架构。不要把整个 `cargo t ace` 改名为 ARM64 通过。

### 3.2 AV 与 A2R

[AV 平台层](../../crates/av-core/src/platform_io.rs)有原始系统调用、固定结构偏移和页大小处理。[AC 控制台](../../crates/native/src/console.rs)和 [AC 平台发射](../../crates/native/src/platform_io_linux.rs)还消费其中的系统调用常量。**AV 在当前机器执行，AC 为目标机器生成代码。** 两者共用的常量必须显式按目标选择。只在模块顶端换一个 `cfg(target_arch)` 会让 Spark 为 x86 输出错误的系统调用。

按[内核系统调用约定](https://man7.org/linux/man-pages/man2/syscall.2.html)和目标 UAPI 校验号表、形参、标志、错误与结构布局。核没有同名调用时的等价操作及语义。文件、目录、时钟、进程、管道、回环、内存映射逐类上机。页大小取实际系统。保留原始字节、取消、超时、权限、句柄与最后一次释放的约束。

A2R 先核本机生成的 Rust、rustc 及最终 ELF。与 AV 共用普通源和独立预期。先通算术、多文件、UTF-8、非法输入、资源清理，再接标准库和受检 UI。A2R 编译链和 AutoUI 的可选依赖可能拉入 ace-native，要求能在宿主构建必要依赖，不以 AC 已能输出 ARM64 为前置。遇未支持路径须明确拒绝。

<a id="native"></a>

## 4. 直接 AC Native 与外部接口

1. **目标描述。** 从 [MnOsTarget](../../crates/native/src/mn_target.rs) 和 [现有常量](../../crates/native/src/config.rs) 逐层传递目标。先证明两个旧目标不变、第三目标可独立描述及防误用。Cranelift 选明确 ISA，核 Cargo 特性实际开启目标后端。单独验证本机和交叉组合，避免依赖 host-arch 恰好命中。
2. **机器码和链接。** 现有 [Linux 支持对象](../../crates/native/src/linux_support.rs) 手工生成 x86-64 入口。ARM64 另交 AArch64 入口、进程参数和栈约定、辅助向量、原始 I/O、退出、ELF 对象与重定位。以 [Arm ELF 规范](https://github.com/ARM-software/abi-aa/blob/main/aaelf64/aaelf64.rst)核机器码、符号、链接、静态依赖及真实执行。先证 Hello、非零和宽退出、陷阱，再扩大语言范围。
3. **运行时。** 分开验 Text、Collections、Scheduler、内存和平台对象。原生 AC 直接产生机器码，证据须追踪生产者和入口，禁止替换为 AV、Gen1 或 A2R。纳入 A09 的同源清单后复查错误、所有权和回收。
4. **FFI。** [Phase 4A](strategy/ace-ffi-completion-roadmap.md#m35-ffi)恢复 Linux 范围。按 [AAPCS64](https://github.com/ARM-software/abi-aa/blob/main/aapcs64/aapcs64.rst)和 x86-64 各自规则验证标量、浮点、聚合、按值返回、跨线程回调、租约、迟到与回收。以真实 C/Rust 双向调用为对照。保留不匹配声明的拒绝。M3 的 1373/1374 提供生命周期样本，新架构适配在 M3.5，M6 仍负责迁移前的 Rust 双向验收。

<a id="ui"></a>

## 5. 图形开发与应用交付

[iced 0.14 的编译特性](https://docs.rs/crate/iced/0.14.0/features)提供两类 Linux 窗口后端。Spark 开发配置启用 X11 与 Wayland，Aunix 发行配置维持纯 Wayland，Windows 保持原入口。先核用户现有改动所在检出、提交、实际 Cargo 特性树及运行协议，避免重复移植。开发 profile 可用 X11 并不意味着 Aunix 可以回退 XWayland。分别核会话、进程选用后端、字体、输入法、焦点、剪贴板、拖放、文件对话框、实际 GPU、软件回退和关窗资源。

- 先验证原生 Iced 窗口和事件，再接受检 AV 与 A2R、独立窗与独立 RQHost。Counter 核键鼠、双实例、重开。Notes 核真实服务、中文、写失败保旧、恢复、重启回读。清单和启动器均要识别架构，OS 不应无条件放开旧包校验。
- 根据 [C01](../../../auto-os/docs/specs/release/m3-release-app-scope.md) 分两套清单。Spark 逐仓盘点所有 Linux 应用，按产品去重，标明依赖、移植状态、失败负责人和验收入口。优先五款首发，再覆盖编辑、阅读、媒体、系统工具及其他产品。未移植和批准的范围外应用需分列。Spark 的扩面不改变 M3 的首发分母。
- Spark 负责开发与高频回归。首个真实包、公共 ABI/宿主或窗口协议变化、系统服务或发行包变化时，在 Aunix 提前抽验。每批应用进入集成镜像后按安装态重测，最终由 D06、J02 核版本和回退。

<a id="cross"></a>

### 5.1 提前推进 Spark → Aunix 的应用构建（X1～X4）

2026-12-18 · [X 线四案](strategy/v06-m35-delivery-roadmap.md#cross)在 S0～S2 期间并行推进。首个可用交付是由 Spark 生成并在 x86-64 Aunix 实跑的 Counter 整包。A2R 依赖受检前端、Rust 发射和宿主工具，可以在直接 AC 的 ARM64 发射尚未实现时交付。构建依赖若引用 ace-native，要求所需库能在 ARM64 编译或按既有特性隔离，不能删除受检入口。

#### 构建的三个阶段

| 阶段 | 执行机和输入 | 必须核实的结果 |
|---|---|---|
| 生成 | Spark 原生运行 Cargo、rustc、构建脚本、过程宏、`emit-aunix-a2r-app` 和 `prepare_ui980_target` | 核实际 ARM64 程序与采用提交。保存受检工程、主题和模块、服务及发射身份。预编译工具存在时也要验版本 |
| 编译与链接 | Spark 的 Rust 目标 `x86_64-unknown-linux-gnu`，Zig 目标 `x86_64-linux-gnu.2.42`，X2 的目标依赖 | 核 Cargo 报告的真实 bin 或 cdylib、机器架构、动态解释器、NEEDED、符号版本及运行库。包 ABI 沿用 `x86_64-unknown-linux-gnu.2.42`。不能仅靠目标字符串证明实际兼容 |
| 安装与执行 | 专用 x86-64 Aunix，普通用户、纯 Wayland、只读包及独立发布清单 | 核受检 A2R 事件和真实服务、数据位置、无现场编译、重开和失败保旧。Nix 包装改写文件后重绑最终身份 |

#### 共享工具与 SDK

1. **X1** 维护一套可复用的目标工具调用，分离宿主与目标子进程环境。Linux 不依赖 Windows 批处理。按目标作用域传递 linker、CC、CXX、AR 及必要的 pkg-config 和链接目录。使用显式选择的 Zig 版本，检查能否生成约定目标。Rust 三元组和 Zig 的 glibc 版本语法分开。保留原 Windows 入口，不默认增加第二套构建器。
2. **X2** 把目标 SDK 定义为可重建、可搬迁且能验证的目标依赖集。Zig 提供的基础链与额外目标库分别记录。首版从实际链接需要的 OpenSSL 开始，按依赖扩充。核 Nix 来源、头与库对应关系、目标文件格式、内容摘要和实际链接路径。不能把单个 OpenSSL 目录当成完整系统根。开发机的 ARM 头库不得混入。只在合法来源和获准范围使用目标材料。
3. **X3/X4** 用同一个版本化工具描述和 SDK 描述。构建记录绑定源码和锁、工具身份、目标参数、SDK 摘要、Cargo 特性、产物及发布清单。按架构、运行库、工具指纹、配置和应用隔离缓存。Windows 与 Spark 结果比较真实语义、适用 ABI 和同一组业务预期，不要求跨工具链逐字节相同。
4. **候选与回退**　每个候选先在独立目录完整装配和核验，再交使用者。编译、链接、验包、切换或任一批次必做项失败时保留前一完整版本。保留首败、原始返回、恢复重试和每个实际执行者。工具、SDK 和发布输入须在归档后可按版本重建，不以其他计划的临时目录为永久依赖。

#### 与其他路线的边界

X3 在具备最小 ARM64 宿主后即可开始实包，不等 S2c 的 ARM 原生安装方案或 S4d 的语言包全部验收。X4 交批量候选与实际业务验证。S4d 消费 X1，继续负责语言、直接 AC、provider 和已有 x86-64 musl 路径。S4e 接 X4，负责发行安装、Nix 包装、版本采用和回退。S2c 仍验 ARM64 开发包。任何一项的结果不得替代另一项目标。发行 ISO 仍由原仓负责。

<a id="delivery"></a>

## 6. 迁移与验收

S0 建每台机器独立基线。S1 通过后允许按已验职责迁移开发，S2 通过后迁移相应应用。S3/S4 的未交付项独立记录。Spark 到 x86-64 的制备先用同源、同预期、同目标和真实 Aunix 对照现有 Windows 交叉路径，核实际包、依赖、错误拒绝和重开。不得仅按二进制逐字节相同判断跨工具链等价。可追溯且等价后按路径逐条切换，保留回退入口。

S5 复算每个平台和后端的承诺、启用、运行、批准差异、失败及未验。报告冷构建、无改动重建、局部改动、发现、热测、峰值内存、磁盘和图形负载。Q1 的 756.815 秒是旧 Windows 样本。保持 60 秒日常与 300 秒 ACE 热测优化目标，按相同工作量比较，不能扣掉不支持的样本宣称达标。最终交付需要实际采用提交、可重制入口、分平台独立复审和 M3.5 联合记录。签收不自动创建发布标签。
