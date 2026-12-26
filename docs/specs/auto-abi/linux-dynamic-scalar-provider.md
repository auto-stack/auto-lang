# AV 动态标量 provider

普通 AV 的 `foreign.scalar`、`foreign.resource` 声明沿用[受检入口](checked-source-foreign-calls.md)和原有能力位。ARM64 的 manual 准入支持 ResourceSig::is_sync_scalar 识别的同步标量、[同步结构体按值调用](linux-aggregate.md)及[通用回调与异步提交](resource-and-callback-bridge.md#linux-ports)。调用者提供经过审核、运行期间保持不变的准备目录。该目录中的描述文件、头文件或 Rust 源和镜像共同构成信任边界。文件摘要用于检测错件和过期，无法证明任意外部函数的原型。

## 进程与声明

| AV 进程 | 声明 target 和 callconv | 机器与参数规则 | 验收边界 |
|---|---|---|---|
| Linux AArch64 GNU | `aarch64-unknown-linux-gnu` / `aapcs64` | ELF64 LE 183，8 GP 和 8 FP | Spark 动态实测 |
| Linux x86-64 GNU | `x86_64-unknown-linux-gnu` / `sysv64` | ELF64 LE 62，6 GP 和 8 FP | 分配与交叉制备，实际调用待 OS-102 V-09 |
| Win64 MSVC | `x86_64-pc-windows-msvc` / `windows-x64` | 原 Win64 前四位置和栈传参 | 本轮 DLL 回归待 W2 |

`ProviderAbi::current` 来自执行进程。Native 编译目标不能覆盖它。`TargetDesc::external_c_abi` 的对应名称为 `aapcs64`、`sysv`、`win64`。旧 manual profile 和 schema 保持兼容。静态 musl 无动态入口。macOS、变参、按值聚合、HFA、回调和异步提交均不在 Linux 标量验证范围内。

## 加载与调用

1. `load_provider` 核对 descriptor 的 schema、kind、provider、准备目录内的镜像和 SHA-256。Linux 的 `dll` 字段可指定现有共享对象名，未指定时 C 用 `lib<provider>.so`，Rust 用 `out/libf0_text_provider.so`。加载前核 ELF64、小端、ET_DYN 与进程机器号。C 同时核头来源、目标与 manual，Rust 重导入源并重算 shim 与构建戳。
2. 过期或缺件由 `foreign.prepared`、`foreign.artifact` 报告。身份、声明和 ELF 错误分别在 `foreign.identity`、`foreign.manifest` 或 `foreign.target` 阶段拒绝。缺依赖或导出落到 `foreign.load`。部分绑定失败释放此次引用。成功时表持有镜像，资源清理早于最后一次释放。C 通用回调与异步仍保留原进程寿命。更换同路径文件前须释放旧表和所有依赖方。
3. `run_foreign_chain_primed` 编译、校验并运行受检源。`ForeignStubTable` 核对代际、签名哈希、参数类型和字符范围。每次最多 16 个逻辑参数、16 个物理字，逐签名更严的限制继续生效。同步固定标量直接返回或以最后一个 GP 指针输出并返回状态码。
4. Linux 将 `f32` 和 `f64` 的原始位按声明宽度放入独立浮点参数组，整数、布尔和 Unicode 标量走 GP。单组耗尽后按源序溢出到 8 字节栈槽，调用前 SP 对齐 16 字节。返回按声明读取 GP、单精度、双精度或 void。非法 Unicode 返回值仍报 `foreign.char`。

## 回调与异步入口

ARM 新增形状以 ResourceSig::is_linux_callback_or_async 为界。标量参数可与通用回调组合，返回标量或 void。异步只允许可跨调用持有的参数，禁止借用和通用回调。每个带 userdata 的回调展开为相邻两个通用字，其后的浮点参数仍按浮点寄存器组分配。异步尾部固定三个通用字，fallible 没有同步 out 指针。原有签名、能力和代际核验仍生效。

Linux Rust 导入器的 async=true 支持 i32/u32/i64/u64、f32/f64、bool 和 char 入参及普通或 fallible 的 i32 结果。生成的 C ABI 包装在提交中完成，状态与值通过 done 返回，捕获 panic 后置标志并拒绝提交。不支持的异步形状由 rust-import.async 等导入诊断拒绝。该属性不导入 Rust Future。

绑定全部成功后，C 的通用回调或异步镜像、Linux Rust 的可存储回调镜像按加载句柄各保留一份进程引用。后台线程可在回调返回后继续执行库中代码，协议不提供线程退出确认。关闭表仍释放句柄、端口和回调租约。更新驻留镜像需更换进程或使用独立的新路径。普通同步镜像按表寿命释放。

## 复验

用目标 C 编译器和 Rust 工具链显式构建 `ace-av` 的 `prepare_1398` example，参数依次为新建目录路径和上表目标三元组。以 `AV_SCALAR_FIXTURES` 指向产物，运行 `cargo test --locked -p ace-av --features test-toolchain --test plan1398_dynamic_scalar -- --test-threads=1`。目标机缺编译器时使用同版交叉制备的测试程序和完整夹具。先在包外核验文件清单与摘要。两份有类型消费者验证 C 与 Rust 导出，另由受检 Auto 源和动态表调用两份 provider。外部互调不覆盖 Auto 回调。


Linux 回调测试用 prepare_1405、AV_CALLBACK_FIXTURES 和 plan1405_callbacks，参数同上。另以 `cargo test --locked -p ace-av --test linux_async` 核生产端口模块。两项均可使用同源 x64 制备件在来宾独立执行。

<a id="plan-1473-spark-scalar-three-way"></a>
## Spark 同步标量三端适用面与静态归档身份（PLAN-1473，SD-01）

- **三端同源同步标量（Spark Linux ARM64）**：`crates/av/examples/prepare_m6_abi.rs` 复用 1398 源码分别制备动态库（`.so`）与 freestanding 静态归档（`.a`，C 对照开启 `-fno-stack-protector`），冻结含源、锁、编译参数、声明、ABI、每件实物 SHA-256 与包外审批的 `manifest.json`/`approval.json`；缺失或身份变更在重开时即拒。
- **AV / 直接 AC / A2R 与直接对端一致**：同一受检 Auto 源经 AV（`av-worker` 动态装载）、直接 AC（`ace-linux-ac-lang --aarch64` 静态链接）与 A2R（`a2x-worker` + `rustc` 链接 Rust 静态库）三端及 C↔Rust/直接 Rust 消费者，验证混合整浮点（`mix` 得 `146.25`、第 9 个浮点、GP 溢出、`-0.0f32`/`-0.0f64` 原始位型、17 参超限拒绝与调用计数）；动态装载（`.so`）与静态链接（`.a`）身份各自独立核验，Linux x86-64（`OS-102 V-09`）与 Win64（`W2`）继续保持原未验边界。
