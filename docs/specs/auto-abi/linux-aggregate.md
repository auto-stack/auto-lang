# GNU Linux 结构体按值调用

本页适用于现有 FFI-2A 自然对齐的 `repr(C)` 结构。与[同步标量](linux-dynamic-scalar-provider.md)共用两种 GNU Linux 进程身份、受检入口、准备目录、声明审核和权限。小端，指针宽度 64，字段自然对齐最多 8。仍要求外部函数与获审声明完全一致。摘要不能从二进制推断 C 原型。

## 准入和边界

- 对包含按值记录入参或直接记录返回的同步签名，`LinuxCall::plan` 在共享合同层检查目标、布局和槽数。数值、布尔、字符、枚举及记录指针可按原有要求同行。显式 fallible out 保留末尾指针和状态码约定，不做隐式结构返回。
- 现有声明限制继续生效。目标展开后最多 16 个物理参数槽，按实际占用的寄存器或栈字计，SysV 隐藏首参和显式 out 计入。ARM 的专用 x8 不扣 x0。超限、回调、异步、裸指针和 C 字符串字段、视图和所有权转移等未适配组合在调用前拒绝。没有新增变参、向量、位域、压缩布局或联合体。
- AV 按进程选帧。动态签名绑定完整字段形状，同名不同布局无法复用已绑定桩。参数先做类型、字段和预算检查，私有副本及结果缓冲活到同步调用结束。直接结果按声明字段解包，只消费有效字节。现有错误处理和失败写回规则不变。
- 原 Win64 手册 profile、序列化投影、位置规则和 1、2、4、8 字节直接值约定保持。Linux 运行时以目标分类为准。

## 分类与传递

| 规则 | AArch64 GNU | x86-64 GNU |
|---|---|---|
| 浮点 | 递归展开嵌套结构及定长数组。同为 f32 或同为 f64 的 1～4 个叶子组成 HFA，优先于大小判断。每元素一个 SIMD 寄存器 | 自然布局 ≤16B 按每 8 字节分类。浮点用 SSE，同一段有整数字段则 INTEGER 优先。两枚 f32 可以共占一段 |
| 其他参数 | ≤16B 连续用 1～2 个 GP。更大时传调用者私有副本地址 | 大于 16B 直接在栈上传整个值 |
| 寄存器不足 | GP 和 SIMD 各 8 个。放不下时整参连续上栈，耗尽该组。落栈的 HFA 保持内存布局 | GP 6 个，SSE 8 个。一个参数需要的任何组不足时整参上栈，撤销该参数的寄存器占用。后续参数仍可用余量 |
| 纯返回 | HFA 用 v0～v3 的低位，其他小结构用 x0/x1。大结构结果地址走 x8 | 整数段依次用 RAX/RDX，浮点段依次用 XMM0/XMM1。大结构结果地址走 RDI，后续 GP 顺延 |

按源序放栈，调用点栈对齐 16。分类分别依据 [AAPCS64 参数与返回规则](https://github.com/ARM-software/abi-aa/blob/main/aapcs64/aapcs64.rst) 和 [AMD64 psABI §3.2.3](https://www.uclibc.org/docs/psABI-x86_64.pdf)。

## 验证范围与复建

Spark 上用 `cargo build --locked -p ace-av --example prepare_1403` 构建准备器，执行 `target/debug/examples/prepare_1403 <新目录> aarch64-unknown-linux-gnu`。令 `AV_AGG_FIXTURES` 指向该目录后运行 `cargo test --locked -p ace-av --features test-toolchain --test plan1403_aggregate -- --test-threads=1`。外部消费者分别调用 C 库和生成的 Rust shim。受检 Auto 源和动态表各调两库。缺件或摘要不符须重新制备。

Native 现有 x86-64 Linux 外部调用在签名与发射时使用同一分类。内存参数通过 Cranelift 的 StructArgument，按字节补齐私有副本。对象生成不承诺静态链接或目标执行。GNU x64 交叉产物的目标机执行归 OS-102 V-09，Win64 实机归 W2。两端未回签前各自保留未验状态。

<a id="plan-1473-arm64-aggregate-three-way"></a>
## Spark ARM64 三端按值聚合实链与负控边界（PLAN-1473，SD-02）

- **替代先前 ARM64 Native 限制条款**：本节替代上文原“ARM64 静态运行时与外部入口不扩展”的旧限，正式确立 Spark Linux ARM64（`aarch64-unknown-linux-gnu` / `aapcs64`）上 AV、直接 AC（Cranelift AArch64 + LLD 静态链接）与 A2R（生成 Rust 桥 + `rustc`）三端同源按值聚合调用能力。
- **AAPCS64 Native 发射与 A2R 嵌套打包**：`crates/native/src/{foreign_lower,lower}.rs` 按 `ProviderAbi::Aapcs64` 路由，支持 `Lane::Single -> f32`（4 字节步进）、HFA 浮点组、B.4 调用者私有副本（`arg.reference`，不改写调用者实参）、`x8` 间接返回（`ArgumentPurpose::StructReturn` 且 Cranelift 返回列表为空）及受控 register-bank 耗尽溢出栈槽（保留 16 物理槽、16 字节栈对齐与既有 SysV/Win64 分类）；`crates/a2x-rust/src/{foreign_bridge,lower_coll}.rs` 支持嵌套 `#[repr(C)]` 结构体（如 `Quad { lo: Pair, hi: Pair }`）递归打包/解包与干净 `void` 返回调用。
- **六原型实测与负控保旧**：经 `prepare_m6_abi` 与 `scripts/m6_abi_parity.py` 在三端及 C/Rust 对端验证全部六种 1403 原型（`bump` `11/22/33`、`rotate` `5.5/-0.5/3`、`swapq` 嵌套 HFA、`mixed` `4.5/-12`、`big` `35/110/18`、`pressure` `29/34`）与变异输入重跑、调用者私有副本未改写及完整字段/原始位型输出；单改源端或 provider 端字段布局、替换 `EM_X86_64` 归档、削减能力、错实参与过期声明均在不兼容调用前拒绝（0 不兼容调用），且先前 `out.elf` 逐字节保留并可重跑，恢复后再次通过。批量切片/写入回滚与 A2R L-05 句柄交 PLAN-1474。
