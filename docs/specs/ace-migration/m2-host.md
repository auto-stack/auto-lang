# ace-migration: m2-host — C/Rust FFI、自动binding与通用宿主资源

> Status: PLAN-967 全部 work 任务（T-F0、T-01..15）与两轮独立复审（final needs_fix →
> scoped **pass** @517920443，2026-11-15）已交付；本文件记录**已验现值接口**与边界。
> 来源：[PLAN-967](../../plans/967-ace-m2-host.md)（§5 冻结合同、§6 T-04 台账、§8/§9 收据）。

## F0 已验接口（AV 真调 Rust 的通用切片）

单一导入输入 = 带版本化注解的 Rust provider 源文件本身；任何 per-function 手写 manifest
均不存在。

| 面 | 接口/事实 | 来源 |
|---|---|---|
| 导入器 | `auto_bindgen::rust_import::import/generate_shim/to_manual_manifest`（格式 `auto.bindgen.rust-provider/1`；注解 `auto-ffi provider/fn`；域外具名拒绝 `rust-import.*`） | `crates/auto-bindgen/src/rust_import.rs` |
| 冻结 provider | `f0_text`：`text_byte_len`/`text_is_ascii`/`text_first_byte`(fallible `empty-input:-1`)/`text_panic_probe` | `experimental/ace/crates/abi/rustside/f0_text.rs` |
| 构建单元 | provider+生成 shim 平铺一个 rustc `cdylib` 闭包（记录 rustc 身份）；`LoadLibraryW/GetProcAddress` 装载并解析导出 | `experimental/ace/crates/abi/src/rust_provider.rs` |
| 物理帧（版本化） | `extern "C" (data: *const u8, byte_len: u64) -> i32|u8`；fallible `+ out: *mut i32 -> i32`，`None`→最小命名负 status；bool=0/1 | 生成 shim（rust_import） |
| panic 通道 | shim 单元内 `catch_unwind` + 导出 `f0_panic_flag()`；宿主每调用后观察并清零→独立 host 失败（`foreign.panic`）；**任何 unwind 都不跨 C 边界**（跨 DLL unwind 宿主不可 catch，实测冻结） | shim 生成 + `av-core/foreign_exec.rs` |
| AV stub 表 | `ForeignStubTable`：拒绝序=身份(unknown-symbol/signature，含 form/ABI 形匹配)→generation→UTF-8→call-bytes(65536)→run-bytes(1048576，每 run 计费输入字节)→reentry，全部在 callee 前；`callee_count` 只计真实调用；`bump_generation` 全表失效 | `experimental/ace/crates/av-core/src/foreign_exec.rs` |
| AV 执行 | `av::execute_foreign`（每 run `authorize_module`+run_bytes 复位）；`abc_verify::verify_abc_foreign`（无表默认拒绝，938 语义不变）；fallible status≠0 → `Trap{ForeignStatus}`（命名表在 manifest error model） | `av-core/src/{av,abc_verify,contract}.rs` |
| 源前门 | `use.rs <provider>`（CST `use-rs-item`，仅 text-record profile；`source.use-rs.syntax/domain/duplicate/provider`；legacy oracle 一致） | `grammars/auto-source.at` + `core/src/source/{cst/project,parser,resolve}.rs` |
| 永久验证 | `ace-abi/tests/cases/rust_f0.rs`（5 E2E：真 cdylib、真 AV 调用、oracle、拒绝、预算、身份/重绑定）+ av-core foreign_exec 单测 + auto-bindgen 单测 | 冻结组 `cargo t` 受影响并集 |

边界（现值开放项，owner 见 KNOWN-DEBT-AND-RISKS D-967-T05）：GrantSet **owner/grant 授权轴**
（F0 已交 identity+generation+form 维；全维账本待后续）；owned String/Vec/Result lane 与
async importer 面（域内为**具名拒绝**，非已交付能力）；F4 日常道 lane-split（f0 编译即被测
行为 vs 显式构建道的固定组结构，治理裁定开放）；运行依赖准入（OS/CRT/ISA 运行轴）归 978
（B-06 正名交接）；1043 `#in` 平台属性在 FFI 腿的选择未行使（已交付后缀装配 Rs 消费）；
ProgramSnapshot/session 链接面（969/E0）。938/939 的 host 注入裸名调用道保持（F0 前门为
"存在即校验"的可用性前门，非强制门）。

## T-08：异步完成端口（中立合同 + 宿主注册表 + 受控真线程 provider）

合同 `foreign-contract/port.rs`（`autoabi.contract.completion-port/1`）：PortValue/PortEvent +
唯一 `completion_disposition` 规则表（publish/drop-late/unknown；cancel 墓碑把迟到完成归为
DropLate 而非 UnknownPort）。宿主 `av-core CompletionPorts`：register/complete/cancel/teardown
绑会话 generation——迟到完成可观察丢弃、绝不发布、绝不触已闭会话；每次状态变更是因果
PortEvent（968 await 消费此，967 不反依 968）。端口绑 generation：teardown/rebind 杀 in-flight
端口（实测）。受控 provider `rustside/f0_async.rs`（真 cdylib、真 OS 线程、真 C-ABI 完成回调）；
`f0_async` 2 E2E（发布/cancel 迟到丢/teardown 迟到丢）。C 侧行（export/callback pin/过期
generation）=939 永久 fixtures（ce-*/callback-*/handle-* decks）。

## T-09/T-10：工程入口与真实预处理 C importer

- **工程入口**：`open_project_session(project_root, provider, generation)`——`use.rs <provider>`
  解析到工程文件 `<root>/<provider>.rs`；binding/shim/构建单元/manifest 全部 open 时从该文件
  派生（工程内不存在 manifest 文件 = V-09"删手写manifest"构造性满足）；具名拒绝
  `rust-import.provider-name/provider-missing/provider-read` + importer 域拒绝。永久正反例
  `f0_project_import_runs_rejects_and_recovers`。
- **C importer**（`auto_bindgen::c_import` + `abi/ctool`）：注解头 = 元数据
  （`// auto-ffi-c provider <name>/<ver> target=...`；`fn` 条目 `form=pure ret=|fallible errors=`）；
  **真 cl /EP 预处理**后解析声明（record/enum/callback/view/out/opaque/static-inline/常量；
  varargs/union/bitfield/packing 逐行具名拒绝）；空标量 spine 遵 939。`open_c_provider`：
  工程 .h+.c → 派生 manifest + cl 编译 provider obj（include 闭包真观察）+ 伴生 .h/.c 暂存；
  `build_c_dll`/`build_c_dll_with`（cl /LD；额外 TU+SDK include 闭包=真实库腿）。target 轴
  冻结校验（`c-import.target`）。冻结 fixtures `cside/f0_c.{h,c}`；`c_import` 4 案。
  F-967-COFF-CB：callback 资源 manifest 在整模 split 道具名 fail-closed（`foreign.callback-lane`
  →939 逐函数 session 道）。

## T-11：Rust importer 扩面（混合帧 + 形状审计 + 双 rustc）

参数域扩至 view+i32/bool 混合（≤4）；T-11 形状审计对 泛型/owned String/Vec/Result/async/
trait对象/&mut 逐项**具名拒绝**（边界行闭合，非静默缩窄）。混合帧 AV 臂 `dispatch_view_scalars`
+ `ViewI32*` callables。双 rustc C-ABI 交叉（stable+nightly，`locate_second_toolchain` 真发现
rustup toolchains 目录）：身份异、接口 facts 同、AV 宿主跑另一工具链 provider；staticlib 同
闭包产物（B-02）。冻结 fixture `rustside/f0_rich.rs`；`f0_rich` 3 案。

## T-12：四端/六路径消费（同一 binding/shim/provider）

| 路径 | 交付 | 永久验证 |
|---|---|---|
| AV/Rust | F0/项目/装配入口 → AV stub 表真调 | rust_f0/f0_int1026/f0_load1043 |
| AV/native | native lowering→caller COFF→rust-lld+import lib→真机器码 | `f0_native_machine_code_consumes_the_same_auto_binding`（exit 9/重绑定 10） |
| AV/C | `build_c_dll` 真 cl DLL 驱动 AV 道 | `f0_av_c` |
| AC | 938 manual + T-03 生产 TestCase 道（`abi/rust-f0-certify-v1` worker 配方，av+native legs） | 固定组 `case-ace-m2-f0-rust-967`（6 案） |
| A2R | `a2x-rust foreign_bridge`（生成 Rust 经同一 shim 导出真编译真运行；域外 `a2r.foreign-unsupported` 保持） | `f0_axr` 2 案 |
| A2PY | `a2x-python foreign_bridge`（ctypes CDLL 装载同一 cdylib、typed `A2xForeignStatus` 异常通道） | `f0_a2py` 2 案 |

V-COVERAGE 六路径全实跑（T-01/T-12 收据）。1043 来源后缀装配消费：见下 AC-LOAD 节。

## T-13：端口×generation 与资源纪律

future 端口绑会话 generation（teardown/rebind 杀 in-flight、迟到丢弃实测）；重入/destroy 一次/
stale/cancel-late = 939 callback/handle/txn decks（native+c 腿）+ `f0_t13` 3 案（映射+fail-closed+
CE export decks 身份绑定）。v1/v2 双 provider 并存：见"ABI 兼容轴"节。

## T-14：精确构建缓存与分发清单

`ProviderBuildCache`（S967B 层，进现有 783 ManagedStore）：BuildIdentity 全轴真读
（provider 字节/shim 字节/rustc `--version`/生成器身份/target/crate-types）。精确失效实测：
provider 编辑翻身份、shim 轴独立翻、工具链轴独立翻、AUTO body 编辑不触键、删工件=miss
（不 stale-green）、双 rustc 两身份一合同。分发清单 BuildRecord JSON（cdylib+staticlib+import
lib+全轴+runtime note）交 978。运行兼容轴与构建缓存**分账**（consumer rustc 变化不强制重建
不变 provider）。`f0_t14` 2 案。

## T-15：钉版本真实库（serde_json + SQLite）

- **Rust**：`// auto-ffi dep <name> <spec>` 注解 = 干净工程唯一依赖配置；
  `build_cargo_provider`（真 cargo 单元 `cargo build --offline` dev profile，cdylib+staticlib
  同闭包；Cargo.lock 实证钉版；解析失败具名 `f0.cargo-build` 带 cargo 自身诊断）。
  fixture `rustside/f0_json.rs`（`=1.0.151`）。
- **C**：SQLite **内容钉版**（`locate_pinned_sqlite` 真读 sqlite3.h `SQLITE_VERSION`；错版
  具名 `f0.sqlite-pin`）；amalgamation 编译一次共享对象（`compile_c_unit`），provider DLL 与
  独立 oracle exe 链接同一 obj。fixtures `cside/p967_sqlite.{h,c}`（open/exec/step/close 线，
  连接为 provider 私有）。
- 验证 `f0_t15` 3 案：干净工程→AV 真调（oracle=进程内 serde_json / 独立 cl oracle exe）；
  磁盘 .db 持久化读写；负控矩阵=错版本/缺库(C1083 具名)/坏 SQL/未开连接/双 close/内嵌 NUL
  路径（`nul-path` 真库边界）/超长（有界回读）/取消(Cancelled+恢复)/资源退出（卸载恰一次+
  重载）/去缓存重建/dist 隔离消费（V-ABI-PACK）/A2PY ctypes 腿。

## IF-CALL：p967.frame/1 受检 tag 参数帧（AC-INT-1026）

Python 适配器（1026）消费的通用调用帧——receiver+positionals+kwargs 走**既有 ViewText 物理道**
（ptr+len），AV 准入级校验（坏帧具名 `foreign.frame` 拒绝且 dispatch=0），生成 shim 内置
类型+游标解码（防御二次门）。**冻结线规**（AV 校验器与 shim 解码器双实现，顺序依赖：
整帧 `foreign.utf8` 门先于帧校验）：

```
p967.frame/1 LF
'r' SP tag SP len LF + <len> payload LF        (receiver)
'p' SP count LF                                  (count 0..=8)
[tag SP len LF + payload LF] x count
'k' SP count LF                                  (count 0..=8)
[namelen LF + name bytes + tag SP len LF + payload LF] x count   (namelen 1..=64)
无尾随字节（精确耗尽）
tags: n(len 0) | i(i32 十进制) | b(0|1) | t(任意字节 ≤4096) | o(u64 十进制)
```

导入域：fn 注解 `frame=p967.frame/1` + 恰一参数 `frame: &F0Frame`（轴/类型/版本不匹配=
`rust-import.frame` 具名拒绝）。shim 生成 `F0Val/F0Kwarg/F0Frame` pub 类型（同 crate 平铺，
provider 零依赖）。opaque `o` 引用 = provider 私有 id 空间（INT-1026 资源模型：单一账本归
provider；跨 provider 递交=具名 bad-handle 拒绝）。独立通用 provider `rustside/f0_tframe.rs`
（标量/text 含 NUL/opaque 注册表/kwargs/panic 探针，绝非 Torch）；`f0_int1026` 2 案
（8 类坏帧 dispatch=0、过期代次拒 admission、panic=host 失败）。

**版本化超集 `p967.frame/2`（PLAN-1129）**。布局不变，在 `/1` 的五种标签之外新增带类型的
浮点值：`d`（f64）与 `f`（f32），payload 为 `<w2> <w1> <w0>`——三个无符号十进制字，把 64 位
位型按 21/21/22 位自高位拆开，每字有界且是最短形式（`0` 单独一位，或首位不是 `0`），故一个值
只有一种编码。`f` 的 payload 另要求高 32 位为零（`w2 == 0` 且 `w1 < 1024`），超出即具名拒绝
而不是截断成 f32。畸形 payload 是具名 `foreign.frame` 拒绝，消息带帧版本
（`p967.frame/<版本> rejected: <原因>`），派发前生效，浮点 payload 的原因字符串在两个实现里相同。
`/1` 帧永不携带 `d`/`f`。fn 注解可写
`frame=p967.frame/2`，该声明同时接受两个线路版本（旧模式只由帧头选择）。生成的 shim 类型随之
增加 `F0Val::F64(u64)`、`F0Val::F32(u32)` 与 `F0Frame::version`（1 或 2，解码器按帧头填写）。
注解是 provider manifest 内容，因而帧版本进入接口身份：`RuntimeCompatibility` 的逐符号签名
哈希对带帧声明显式纳入版本，`/2` 需求遇 `/1` 供给是具名 `m2build.compat.symbol-signature`。
AV 校验器与 shim 解码器是同一字节集的双实现，仍须同步修改；两个实现的测试 `include!` 同一张
样本表 `crates/auto-bindgen/src/frame_wire_samples.rs`（手写行加确定性生成器），所以它们对同一
批帧给出相同判定（`frame_wire_1129_tests`、`frame_shim_prelude_tests`、`f0_int1026`、
`py_float_1129`）。shim 解码器的源文本单独放在
`crates/auto-bindgen/src/frame_shim_prelude.rs`：
生成器 `include_str!` 原样拼入 provider，单元测试 `include!` 编译同一份文本，解码规则因此在
不用生成 provider 的情况下也可直接受测。未声明帧的符号签名哈希不变。

## AC-LOAD：1043 来源装配的 Rs 消费（V-LOAD）

`open_assembled_rs_provider_session(root, entry, ctx, generation)`：原样消费 1043 交付 API
（`discover_provider_sources` → `assemble_package_inputs` → **Rs 实现层**源 → 同一
importer/shim/build 链；无 av.rs loader）。公共 `.at` = Auto 适配器（各后端同一份），`.rs.at`
= Rust provider 实现；FFI 腿点名 `ProviderChoice::Kind(Rs)`（Auto 默认 at 便携体，无则具名
拒——1043 语义原样）。装配自身具名错误以 `load.*` 前缀传播；选中输入编辑→provider digest
翻→同入口重建；未选兄弟（如 `.py.at`）→digest 不变。`f0_load1043` 2 案。

## ABI 兼容轴（Windows 交付面；AC-ABI-COMPAT）

- **工件×manifest 交叉**：cdylib PE machine 字段（e_lfanew→PE 签→machine=0x8664）对照
  manifest target——真读工件头，非信任标签；staticlib 为 `!<arch>` 归档形态（原生重链接
  分发形，B-02）。错 target 注解=投影冻结拒绝。
- **接口轴**：ghost 符号/form 翻转=importer 具名拒；**可选增量**（v2=v1+新 fn，required 超集）
  旧 caller 经同一 AV 管线重准入；required 破坏→前门 `source.undefined`。
- **双代并存**：v1/v2（body 编辑）双 DLL 同时装载为独立单元；v1 opaque 交 v2=provider 注册表
  具名 bad-handle（跨代不接管）；v1 退出 v2 存活；重载可用。
- 跨 rustc 交叉与缓存身份见 T-11/T-14 节。运行依赖准入（CRT/OS/ISA）归 978（B-06）。
  `f0_abi_axes` 3 案。

## T-02：既有应用桥逐项映射与旧数字 ID 兼容裁定（2026-11-14）

| 既有桥 | 旧实现（producer→consumer） | 新 ACE 归属 |
|---|---|---|
| C 桥 | `use.c`/`use c` 源语法（`use_scanner.rs`/`parser/statements.rs` UseKind::C）→ `auto-bindgen` 预置 5 头 manifest（extractor）→ `auto-lang-core/vm/ffi/c_ffi.rs` libloading → 旧 AutoVM | 公共工程入口与真实预处理 importer：T-09/T-10；`ace.m2.p967.source01`（strlen）按原支持域映射 |
| Rust 桥 | `use.rs`（UseKind::Rust）→ `trans/rust`（a2r 源到源）+ `project_fixups.rs` manifest 静态/动态 wrapper → rustc | F0 auto importer（本文件上表）已交借用 UTF-8 域；完整公开元数据/泛型/owned：T-11；A2R 同源腿：T-12 AXR0 |
| Python 桥 | `use.py`（UseKind::Python）→ `trans::python`/`py_known` | A2PY 目标（1042 已交 readiness）；INT-1026 通用 tag 帧消费：T-09/11/12/13/14 分维度，T-12 接 AV |
| 旧 native 数字 ID | `auto-lang-core/vm/host_bridge.rs` 数字宿主 ID 直通 | **只作兼容映射**：新权威是 provider/symbol/content_version/form+generation 身份（F0 已交 identity+generation 维；owner/grant 维 T-13）。任何新代码不得以数字 ID 授权 |

会话组合层（T-02 交付）：`ForeignSession`（av-core `foreign_exec`，open/bind/execute/teardown/
rebind/adopt）+ `F0Session`/`open_f0_session`（ace-abi `rust_provider`，build→admit→load→bind
一体保活，Drop 恰好释放库一次）。永久生命周期正反例：`f0_session_lifecycle_success_teardown_
unauthorized_rebind`（V-02 合法身份真成功；V-01 teardown 后 admission 与 execution 双拒且
dispatch 计数冻结；V-06 空绑定 unauthorized 且 callee_count=0；provider 重绑定同入口恢复）。
V-03 cancel/late 与回调形态 V-04 全量仍在 939 native 道（callback/txn fixtures）直至 T-08
异步完成端口；V-05 重入 = foreign_exec 单测 + console ProviderScope 同律。

## T-FRAME：受检可写输出借用帧（PLAN-1064 SD-FRAME，2026-11-17）

- **合同与自动绑定（无手工 manifest）**：`ace-foreign-contract` 新增 `ResKind::OutBytes`；`crates/auto-bindgen/src/{rust,c}_import.rs` 从 Rust `&mut [u8]` 与 C `(uint8_t* dst, uint64_t cap)` 自动导出输出帧声明（保留 `&mut i32` 等非字节切片的 `rust-import` 具名拒绝，不放宽任意 `&mut`）。
- **物理执行与守卫（`av-core::foreign_exec`）**：新增 `OutBufferFrame` 与 `dispatch_view_out_bytes`，在调用前校验 `owner`/`origin`/session `generation`/可写权限/`0 <= off <= cap` 与 `run_bytes` 预算，分配带前导/尾随 guard bytes 的隔离暂存区并在返回后校验 `0 <= n <= cap` 与 guard bytes 完整性（错写即主机失败、`0` 字节泄露，过期/取消/跨代帧调用前拒、`callee_count = 0`）。
- **永久证据与 B 分账**：`ace-abi::out_frame_1064`（3 E2E：`v_frame_rust_provider_read_into_and_guards` / `v_frame_c_provider_read_into` / `v_frame_security_lifecycle_and_import_negatives`）+ `auto-bindgen` 10/10；`AC` native 机器代码侧 `OutBytes` 调用与帧守卫校验已依 `SD-AC-STAGED` 移交 `PLAN-1068 T-03`。

## 普通 AV Rust 工程（IF-ACE-AV-RS-PROJECT/1）

Windows/MSVC 的 `ac-build` 从工程声明读取 Rust provider 源与可选锁文件。普通 Auto
的 `use.rs` 引用该源声明的 provider 身份。967 生成的 C-compatible shim、受检声明和
`F0Session` 由 1093 普通编译入口消费，产出带 owner 的 ABC。执行时先按当前会话代次
重新准入 ABC，再逐调用声明检查当前授权。SDK 每次打开新的会话，provider DLL 从 SDK 与
系统目录解析运行依赖。

已验证的工程调用包含借用 UTF-8、空串、provider 换版以及带锁的 Rust 依赖。在同一已打开
会话重放工程 ABC，撤权、预取消和关闭后旧代次均为零新增派发。shim 隔离 Rust panic，
同一会话随后可以执行合法调用。

Rust 注解的 `owned_open`、`owned_borrow`、`owned_close` 共享 `owned=Type`，分别核
`Box<Type>` 返回、`&Type` 只读借用和消费 `Box<Type>`。编译到中立资源声明，Auto 按
939 既有整型句柄表面传值。会话把 guest token 绑定到真实 provider、资源类型和代次，并
对原 DLL 持有代码租约。显式关闭在调用原方前撤销条目，错误或会话关闭由原方处理剩余条目。
工程和搬移后的 SDK 均验证恰一次析构，双关闭具名拒绝。

Rust 的 `form=pure ret=i32` 可以声明 `(&F0Callback, i32, i32) -> i32`。Auto 参数
使用同签名的函数值，可捕获 Auto 局部变量。Rust 通过 `cb.call(ctx, item)` 在原 AV 执行
链内同步调用。回调借用限于本次调用和原线程，共用原执行的指令、栈帧和墙钟预算。回调
期间禁止再次进入 host、foreign 或调度器，闭包的错误保留原 AV 结果。

`form=complete_sync` 和 `form=complete_async` 接收一个 `i32`，完成值也是 `i32`。
同步 provider 在调用线程执行，异步 provider 在持有 DLL 租约的后台线程执行，调用方在该
指令等候端口的值。取消或墙钟耗尽时，调用方先离开，后台线程保持租约直至返回。每次调用
的状态独立传回，后台 panic 不会污染前台调用。端口绑定到 `ForeignSession` 的代次并
至多发布一次。取消或关闭只产生一次 release，后续到达记录为 late drop。

工程和 SDK 共用 Windows x64 MSVC C ABI。导入清单为 `auto.bindgen.rust-provider/1`，
普通闭包产物使用 `auto.abc.av-closures/1`。SDK 使用 `ace-m2-build/sdk-recipe/1`，
绑定描述为 `ace-m2-build/av-rust-program/1`。输入与交付可从工程标识、Rust 源和 shim
摘要、锁文件摘要、目标、ABC 与 DLL 摘要及运行授权核对。包内 `targets/av/program.abc`、
`targets/av/rust-program.json` 与 `providers/rust/provider.dll` 是 AV Rust 运行闭包的
主要工件。后续工程通过同一个 `ac-build build|sdk|run` 入口消费接口。

## A2R 工程运行时面（PLAN-1116）

- **调度/异步**：任务/actor 沿用 968 共享脱糖与 sched_rt.txt 运行时；异步块与
  `~T` future 函数为惰性 future（首用物化，正数=ask 活 port），`await` 按符号
  分派。生成器状态机走语言通道；显式 next/close 的所有权合同=非 Copy owned
  Assign/消费杀源 + 状态字段写回（AV 句柄别名 vs A2R 逐读克隆的桥）。
- **外库**：worker `run-language` 的 `foreign` 段（声明形，同 AV）经全身份轴复验
  （descriptor/digest 重导/stamp/DLL sha）入 `compile_language_source_with_foreign`
  公共前门；降低时校验 967 冻结 bridge 域；链接=cdylib import lib，DLL 为进程依赖；
  `AutoTrap::Foreign(i32)` 仅语言通道 trap 集。详见
  [project-runtime-and-distribution](../auto-a2r/project-runtime-and-distribution.md)。

## C 测试 provider 的重建来源与身份（PLAN-1125）

- **来源**：AV 日测用的 C provider `parity1093_c` 以入库工程为唯一来源
  （`experimental/ace/crates/foreign-contract/c/parity1093_c/`：注解头 + provider
  单元 + SDK-include 实现单元）。仓库内另有 1094 遗留的 `.c-build-parity1093_c/`
  镜像（含 `.obj`），是 `open_c_provider` 写在源目录旁的构建副产物，**不是**输入。
- **显式准备边界**：`prepare-av-providers`（`toolchains.json` 的 `av-providers`，
  debug profile）在预热阶段把工程暂存到 `<root>/out/c-provider-src/` 再编译，被跟踪
  树零写入；运行阶段只消费已备闭包，缺工件具名失败。`ACE_AV_C_PROVIDER_DIR` 未设
  = 具名 skip。
- **身份**：描述符新增 `source_sha256`（三个源文件）；`provider_digest` = 注解头
  blake3。DLL SHA-256 逐次链接不同（PE 时间戳），不作为跨次可复现身份，仅在单次
  闭包内由 worker 对实际 DLL 重验。
- **worker 侧新增拒绝**：头源摘要与 `provider_digest` 不一致、manifest.provider 与
  闭包 provider 不一致均为 `foreign.identity`，发生在 LoadLibraryW 之前。旧 worker
  读新描述符因 `deny_unknown_fields` 报 `foreign.prepared`（fail-closed）。
- 规则正文与 oracle 见 [language-parity](../auto-av/language-parity.md) 的
  PLAN-1125 增量。

## PLAN-1150：Shell 宿主内建（`shell.host/1`）与公开桥

> 来源：[Design 62](../../design/62-ace-host-callback-lane.md)、
> [PLAN-1150](../../plans/archive/1150-ace-host-shell-callback-lane.md)。承接 auto-shell
> [PLAN-084](../../../../auto-shell/docs/plans/084-ace-av-script-pilot.md) 的宿主回调缺口。

嵌入宿主（首先是 auto-shell 的 `ash`）经公开接口把 Shell 操作交给 AV 脚本。机制仿
`widget.host/1`：源级目录把裸名映射到固定宿主符号，降级为宿主 import，执行器在
`PlatformCall` 分支查平台操作表之前分流，把真实 `Value` 写回槽位。不改 `HostCall` 的
指令形状，不新增 MIR/ABC 指令。

| 面 | 接口/事实 | 来源 |
|---|---|---|
| 内建目录 | 能力位与类别同为 `shell.host/1`。`system(cmd) -> StrOwned`（`auto.shell.system.v1`，去掉末尾的全部 CR/LF）、`shell_query(cmd) -> Dyn`（`.query.v1`）、`shell_run(cmd) -> I32`（捕获的两条流作为本次运行的 console 输出写出：经同一个 console 宿主、同一套字节预算，先 stdout 后 stderr，不修整；所以带 `shell_run` 的模块需要 console 宿主）、`system_status() -> I32`（宿主报告的最近一次执行的退出码，`run` 与 `query` 两条路径都算）、`export(k, v) -> I32`、`exit(code)`（源级 Unit，import 签名记 I32） | `experimental/ace/crates/core/src/source/shell_ops.rs`、`experimental/ace/crates/av-core/src/shell_host.rs`、`av.rs` |
| 名字归属 | 这些是裸名：仅在嵌入方请求 `shell.host/1` 时参与解析；脚本自己的同名函数或局部优先；不带能力位时目录完全不参与——纯源码入口得 resolver 的普通未解析诊断，包面沿用绑定层自己的 `unknown function`（`source.module-symbol`），与目录存在之前相同 | `core/src/source/{resolve,packages/binding}.rs` |
| 记录形态 | 宿主以 JSON 交回记录，通常是对象数组；`shell_query` 用 `json.value/1` 的解析器转成 `Dyn`，脚本可 `rows[0].name`。数组之外的 JSON（对象、字符串、数字）也作为 `Dyn` 接受，是宿主自己的选择。空或纯空白的应答视为 `[]`；以 BOM 开头被拒；不是 JSON 的应答是具名失败 `<symbol>: records are not valid JSON: …` | `av-core/src/shell_host.rs` |
| 错误 | 宿主拒绝或失败成为 `ExecOutcome::Error { message, span }`，消息带宿主文本；该次运行里宿主不再被调用。命令非零退出不是错误 | `av-core/src/shell_host.rs` |
| 取消与重入 | 分派前查取消标志，置位则 `Cancelled` 且宿主不被调用；回调在途时再次触达宿主得 `host.reentry` | `av-core/src/{shell_host,av}.rs` |
| 上限 | 每次调用每条流 1 MiB（沿 `json.value/1`），记录的 JSON 文本同样 1 MiB，另受 json 解析器的节点与深度预算约束。文本、JSON 文本、节点或深度任一超限都是 `Resource`（执行器报 `DynTypeNodes`），不截断成成功，也不改写成文本错误；非法 UTF-8 是具名失败。`shell_run` 写进 console 的字节与 `print` 同样计入 console 的输出预算（每次运行 1 MiB，每次调用 64 KiB 一块）与指令步数（每字节一步）。缺省预算下指令步数（100 万）先于 1 MiB 上限耗尽：一条流写到约 983,040 字节时得 `Resource { InstrSteps }`，此前写出的字节已在 console 里；结局是资源拒绝，不是截断成功。`print` 对超过 64 KiB 的整行整行拒绝，`shell_run` 按 64 KiB 分块写出，这是设计上的差别。import 上记录的 `max_call_bytes` 是 65,536，只参与 ABC 序列化与准入，不在调用时执行 | `av-core/src/{shell_host,av}.rs` |
| 资源 | 记录与捕获的文本都是脱离 arena 账本的 Rust 自有值（句柄没有 arena hook），随帧释放：计数分配器下，持有约 1 MiB 宿主值的运行结束后存活字节回落到运行前。运行期间记录受执行器 8 MiB 活槽位预算约束，超出得 `Resource { SlotBytes }`；arena 账本本身闭合。脱离账本的文本不计入活槽位字节，运行期没有总量上限，只按每次调用 1 MiB 受限——这是执行器对脱离账本文本的既有性质 | `experimental/ace/crates/av/tests/p1150_release.rs`、`tests/cases/plan1150_shell_host.rs` |
| 宿主挂载 | `shell_host::with_host(Option<Arc<Mutex<dyn ShellHostProvider>>>, body)` 与 `with_borrowed_host(&mut dyn ShellHostProvider, body)`：闭包执行期间，本线程上起的运行可以触达该宿主；闭包返回或展开时恢复先前的挂载。没有可被乱序释放或遗忘的作用域对象。挂载是线程局部的；借用的宿主遮蔽嵌在它闭包里的共享挂载 | `av-core/src/shell_host.rs` |
| 公开桥 | `auto_lang_ace_host::shell_bridge::{ShellHost, ShellRun, ShellHostError, run_shell_script}`，签名不含 ACE 内部类型。`ShellHost` 的方法内建各取所需：`run(cmd)` 捕获（`system` 取 stdout，`shell_run` 取两条流与退出码，宿主自己不打印）；`last_status()` 报告最近一次执行的退出码，`run` 与 `query` 两条路径执行的命令都算，`system_status()` 返回它；`query(cmd)` 交回记录的 JSON，默认是 `query_from_run(cmd)`（取 `run` 的 stdout），只对一部分命令走结构化路径的宿主覆写 `query` 并以 `self.query_from_run(cmd)` 回退——在覆写里调用 `query` 本身只会回到覆写；`export(k, v)`。脚本在普通 Auto 车道编译（顶层语句即脚本体）。前端（编译、实例化、降级、校验）在标准 VM 栈的线程上进行（`vm_thread_stack_size`，缺省 16 MiB），执行在调用方线程上一次——嵌入方可以在 1 MiB 的主线程上调用。前端线程起不来或在其上 panic 是 `HostFailure { code: "ace.executor/infra" }`。`AceRequest` 不改：`console` 是 console 的唯一授权来源，`cancel` 即宿主的标志，`wall` 限界 | `crates/auto-lang-ace-host/src/shell_bridge.rs` |
| 永久验证 | `ace-av`：`plan1150_shell_host.rs` 19 例、av-core 单元 9 例、`tests/p1150_release.rs` 1 例；`ace-facade`：`auto-lang-ace-host/tests/p1150_shell_bridge.rs` 14 例（`#![cfg(windows)]`，非 Windows 目标上不编译）；`ace-source`：`shell_ops.rs` 目录单元 3 例与绑定层能力位门 1 例 | 同左 |

边界（现值开放项）：

- `exit(code)` 沿既有映射为 `HostFailure { code: "av.exit" }`，码在消息里（`process exit requested: <code>`）。
- Dyn 上没有 `.len()`，不能 `for … in`；Dyn 也不能直接作为 `print` 的实参，须先与文本拼接；布尔或数值成员与文本拼接是运行期 `DynTypeMismatch`；下标越界是 `ListIndex`；缺成员读是 `ObjectMissing`。
- 嵌套成员链让前端递归：三层以上的成员读链在 1 MiB 的栈上编译期溢出。公开桥在 VM 栈的线程上编译：缺省 16 MiB 下约 90 级以内可以编译，更深的仍会溢出前端线程并中止进程（`RUST_MIN_STACK` 调大可以缓解；足够深时降级器给出 `mir.lower.depth` 的具名诊断）。根因在前端既有的递归，不在本节；直接调用前端的一方要自己保证栈足够。
- `shell_query` 不保留 stderr；它执行的命令的退出码经 `system_status()` 可读，由宿主报告。
- `run_shell_script` 的任何拒绝都在运行之前：argv、stdin 文本、非默认入口、额外能力位、`grants`、`provider` 各得具名拒绝（`ace.<字段>/unsupported`）；脚本写 console（`print`、`eprint` 或 `shell_run`）而请求未选 console 得 `ace.console/required`，宿主零调用。只与宿主往来、不写 console 的脚本不需要 console 车道。
- 能力位是解析期的门，加上 `validate_import` 在 `verify_mir` 里的结构核对；单模块的 `execute_sched` 车道没有运行期的能力位授权检查。
- 文本上限 1 MiB 沿 json 原语，待 auto-shell 的真实脚本确认是否需要调整。
- 值跨运行携带（`state_save` 与类型化读取）和执行中取消的观察点由 [PLAN-1157](../../plans/archive/1157-ace-shell-host-state-carry.md) 交付，见下一节；会话内的回调与 console 由本节的公开桥承载。

## PLAN-1157：状态携带内建（`shell.host/1` 的 `state_save` 与类型化读取）

> 来源：[Design 62](../../design/62-ace-host-callback-lane.md) 阶段 2、
> [PLAN-1157](../../plans/archive/1157-ace-shell-host-state-carry.md)。承接上一节：`run_shell_script` 是无状态入口，
> 每次运行从空程序开始，脚本声明的绑定在运行结束后不存在；嵌入宿主（auto-shell 的交互会话）要在多次运行之间
> 保留值，只能由脚本自己交出来。

机制与上一节相同：源级目录的六个裸名、宿主 import、`PlatformCall` 分支分流；不改 `HostCall` 的指令形状，不新增
MIR/ABC 指令。`av.rs` 的 `PlatformCall` 分支没有改，新符号落在既有的 `ShellOutcome::Value` 臂上。

| 面 | 接口/事实 | 来源 |
|---|---|---|
| 内建目录 | 能力位与类别同为 `shell.host/1`。`state_save(key, value)`（`auto.shell.save.v1`，源级 Unit，import 签名记 I32）、`state_load(key) -> Dyn`（`.load.v1`）、`state_load_int(key) -> I32`（`.load-int.v1`）、`state_load_text(key) -> Str`（`.load-text.v1`，自有文本）、`state_load_bool(key) -> Bool`（`.load-bool.v1`）、`state_load_float(key) -> F32`（`.load-float.v1`）。键都是文本，元数固定 | `experimental/ace/crates/core/src/source/shell_ops.rs`、`experimental/ace/crates/av-core/src/shell_host.rs` |
| 可携带的值域 | `state_save` 的值形参记 `Dyn`，按 `json.stringify` 的既有规则在调用点放行并擦除（解析器的 `coerce_dynamic` → HIR `DynCast` → 降级的 `DynPack`）。这条车道是闭包 profile，降级的 `collections()`、MIR 校验的 `dynamic_values()` 与 ABC 的闭包族都已在位，没有一道门需要放开，脚本也不因此得到 `json.value/1`。**能携带的叶子只有** `int`、`bool`、`float`、`double`、`char`、两种文本值、`nil` 与动态值；列表、元组、对象、变体与记录按它们装的东西判断（递归类型不会绕过）。实参的类型里只要有别的叶子——函数、窄整数（`u8`、`i8`、`u32`）、64 位整数（`i64`、`u64`，它们能擦除，但没有类型化读取）、任务句柄与 future（`Task`、`TaskRef`、`ask` 的 future、`Deferred`——其中 `TaskRef` 与 `Deferred` 两种是按代码读出的）——解析器就在调用处给出 `source.shell-host-argument`（`shell host builtin \`state_save\` cannot carry a value of type <实参类型> (<叶子>) : …`，原因是三者之一：`a function is carried as source`、`only \`int\` has a typed read, not <叶子>`、`<叶子> is not a value that can be saved or read back`），带实参的跨度，不留给校验器（校验器对窄整数的拒绝没有源码跨度）。这是裸着或装在**类型化**容器里（`[i64]`、`(int, i64)`、记录字段、变体载荷）的情形。静态元素类型为 `Dyn` 的容器——对象字面量、混合的列表字面量 `[1, 7i64]`——的类型里没有叶子可查，里面的东西留给字面量自己的擦除与保存：函数与窄整数由校验器在擦除处拒绝（函数带跨度：`verify/verify.dyn-cast`；窄整数不带：`mir.dyn.whitelist`，没有 `state_save` 时结果相同）；`i64` 作为 JSON 数字携带，读回时在 32 位之内是 `int`（`[1, 7i64]` 读回后 `rows[1] + 0` 得 7），超出 32 位是双精度（`[1, 5000000000i64]` 读回后 `rows[1] + 0` 得 `run/av.trap/DynTypeMismatch`）；`u64` 在保存处被拒（`json.stringify: cannot serialize u64`，见「错误」）。借用来的文本元素直接作实参（`state_save("k", xs[0])`、`xs.get(0)`、`for x in xs` 的循环变量）由校验器以 `verify/verify.view-escape` 拒绝（跨度经桥带到实参），与 `var y = xs[0]` 在绑定期被拒是同一条规则。`Unit` 从来不是值，没有 `(str, unit)` 的重载 | `core/src/source/{shell_ops,resolve}.rs`、`lowering/src/hir_adapter.rs`、`av-core/src/mir_verify/mod.rs` |
| 名字归属 | 与上一节相同：仅在嵌入方请求 `shell.host/1` 时参与解析，脚本自己的同名函数优先，不带能力位时得普通的未解析诊断 | `core/src/source/{resolve,packages/binding}.rs` |
| 保存的分流 | 按擦除后的**运行期形状**：`I32`、`Bool`、`F32`、`F64`、文本成为对应类型的宿主值（`F64` 保持精度，`F32` 展宽：`0.1` 到宿主是 `0.10000000149011612`），其余经 `auto.json.stringify.v1` 取 JSON 文本成为记录值：列表、对象、名义记录、元组（按键位 `{"0":1,"1":"a"}`）、动态值，里面的 `nil` 是 `null`。交到宿主的记录值一定是合法的 JSON：不在 JSON 值域里的类型（`char`、变体）、不是有限值的数，以及 `Dyn` 元素容器里的 `u64`，都在保存处被拒（见「错误」）。从动态值里取出的标量成员也是标量（`rows[0].n` 是整数），`rows[0]` 是它的 JSON。序列化器带 `F32` 分支（这条车道的浮点字面量是 `F32`，含浮点成员的容器照常序列化）。保存交给宿主的是副本，脚本自己的绑定在调用之后照常可用。什么都不打印 | `av-core/src/{shell_host,json_value}.rs` |
| 读取 | 宿主的 `load` 交回 **JSON 文本**（文本带引号，标量是它的 JSON 写法），经 `auto.json.parse.v1` 变成值：`state_load` 直接交回这个动态值；四个类型化读取在解析后的值上取对应标量。`state_load_float` 接受整数写法（`2` 读成 `2.0`）与整数值的浮点写法；超出 `float` 上限的数（`1e39`）是具名失败 `… is not a finite number`，不交回无穷；小于 `float` 下限的数（`1e-50`）读成 `0`。`state_load_int` 对 `1.5`、`2.0`、`1e2`（解析器把它们当成双精度）与超出 32 位的整数拒绝。形状不符是具名失败 `<symbol>: state for \`<key>\` is not an integer \| text \| a bool \| a number \| a finite number`；不是 JSON——包括空串与纯空白——是 `<symbol>: state for \`<key>\` is not valid JSON: …`。没有「空串当空列表」的特例（与 `shell_query` 不同）。键不存在由宿主报告，成为带宿主文本的运行错误。宿主交回的文本里的 `\u` 转义不配对代理对：`"\ud83d\ude00"` 读回两个替换字符（U+FFFD）；原始 UTF-8 逐字往返。宿主要携带非 BMP 文本就写 UTF-8 | `av-core/src/shell_host.rs`、`av-core/src/json_value.rs` |
| 默认实现 | 执行器的 `ShellHostProvider` 与公开桥的 `ShellHost` 都带 `save`/`load` 的默认实现，返回 `state carry is not supported by this host`：不携带状态的宿主不用改。车道层直接挂宿主时消息没有前缀；经桥是 `Diagnostic { stage: "run", code: "av.error", message: "shell.failed: state carry is not supported by this host" }`（前缀属于桥的 `ShellHostError`，与上一节的拒绝相同）。六个内建各得这条拒绝，回调一次都不发生 | `av-core/src/shell_host.rs`、`crates/auto-lang-ace-host/src/shell_bridge.rs` |
| 错误 | 宿主拒绝或失败、形状不符、非 JSON、序列化不了的值都是 `ExecOutcome::Error { message, span }`，该次运行里宿主不再被调用。能擦除但保存不了的值：`char` 与变体（`enum` 的臂、`Some(1)`、`None`），无论裸着还是装在列表、对象、元组或记录里，得 `auto.shell.save.v1: value cannot be serialized: json.stringify: cannot serialize char`（或 `variant`）；不是有限值的数（`5.0 % 0.0` 得 `NaN`、`f32` 上限的两倍得 `inf`），裸着或装在容器里，得 `auto.shell.save.v1: value cannot be serialized: a number that is not finite has no JSON spelling`；`u64`（只有装在 `Dyn` 元素的容器里才到得了这里，`[1, 1u64]`）得 `auto.shell.save.v1: value cannot be serialized: json.stringify: cannot serialize u64`。宿主都没被调用 | `av-core/src/shell_host.rs` |
| 上限 | **读取**：文本恰好 1 MiB 可以，多 1 字节是 `Resource`；json 解析器另有节点预算（65,536）；擦除只接纳 127 层嵌套（值树高 128）——第 128 层起，合法 JSON 也得具名失败 `… is not valid JSON: json.parse: value erasure rejected (av.resource.dyn-depth)`；取回的列表受运行期活槽位预算（8 MiB）约束，52,426 个整数可以读回、52,427 个得 `Resource { SlotBytes }`（这个边界随脚本自己占用的槽位与绑定的大小移动），所以保存能接受的最长列表（65,536 个元素）读不回整份。**保存**只有两种上限，都是 `Resource`：文本或 JSON 文本超过 1 MiB；序列化深度超过 256。保存没有节点预算。深度上限其实到不了：前端栈够大时（32 MiB）擦除白名单先在第 256 层拒绝打包（没有源码跨度）、255 层的列表字面量能保存；公开桥缺省的 16 MiB 前端栈上 193 层能保存，194 层起进程先因栈溢出中止（见边界）。文本上限能否到达取决于字节是怎么产生的，不取决于值的来历。保存量的是 JSON 文本，缺省预算下，凡是没按步付过钱的字节都可能把它推过线。裸文本不能：拼接按字节计步，100 万步大约拼出 999,900 字节（600 字节翻倍九轮是 307,200 字节、第 614,022 步到宿主，十轮先得 `InstrSteps`）。装在容器里有三个来源到得了：(1) 数字从二进制值重新写出，不按长度计步——json 原语按位置写出数字，`1e-300` 是 302 字节，3,460 个这样的元素是 1,048,381 字节、可以保存，3,461 个就超限（`shell_query` 之后 `state_save` 的形状，只要被查询的工具用指数记号输出很小或很大的数）；脚本自己算的 `double`（300 次除法，打印成 318 个字符）放进列表字面量，3,280 个是 1,046,321 字节、可以保存，3,290 个就超限。(2) 文本里要转义的字符，每个在 JSON 里是 2 字节（`"`、`\`，以及换行、制表等五个控制字符的短转义）或 6 字节（其余 28 个控制字符，含 U+007F，`\u00XX` 这样的长转义）——对象字面量里一段 524,284 个换行的文本恰好是 1,048,576 字节、第 524,366 步保存成功，524,285 个就超限；174,761 个控制字符可以保存，174,762 个就超限。(3) 宿主交回的文本（`system()` 的输出、`state_load_text` 读回的文本），它的字节不按长度计步（`system()` 调用本身约 14 步，与交回的字节数无关）——30 万行文本裸着是 899,999 字节、能保存，装进对象字面量后一次 `run` 之后就超限。三者被拒的那次保存都不触达宿主（`save` 没被调用；之前的那次 `run`、`load` 或 `query` 照常发生），结局都是 `Resource { DynTypeNodes }`，缺省预算下的结局已由仓内用例验证；深度上限没有用例（到不了）。`Resource` 的类别各有其名：文本预算与节点预算报 `DynTypeNodes`，列表长度报 `ListElems`，活槽位报 `SlotBytes`，指令预算报 `InstrSteps`，函数表报 `TableEntries`。列表自己的两种上限发生在保存之前：列表长度超过 65,536 时 `push` 得 `Resource { ListElems }`；两万三千个元素的列表字面量（69,000 个表项，每个元素占三个）在校验期就得 `Resource { TableEntries }`，边界约 21,841 个元素 | `av-core/src/{shell_host,json_value}.rs`、`av.rs` |
| 取消与重入 | 与上一节相同。预置的取消标志在第一次回调之前就被看到（`Cancelled`，宿主零调用）；宿主在 `save` 里自己置位的标志让运行在下一条语句之前以 `Cancelled` 结束，宿主不再被调用；`save` 里再触达内建得 `host.reentry`，外层保存照常完成；`save` 或 `load` panic 时在途标志与挂载都不留 | `av-core/src/{shell_host,av}.rs`、`av/tests/cases/plan1157_state_carry.rs` |
| 公开桥 | `auto_lang_ace_host::shell_bridge` 加公开的 `StateValue { Text(String), Int(i32), Bool(bool), Float(f64), Records(String) }`、常量 `NO_STATE_CARRY`，以及 `ShellHost::save(key, value)` 与 `ShellHost::load(key)`（默认 `ShellHostError::Failed(NO_STATE_CARRY)`）；适配器原样转发到执行器的提供者 trait。公开项里没有 ACE 内部类型（执行器值的转换是私有的） | `crates/auto-lang-ace-host/src/shell_bridge.rs` |
| 永久验证 | `ace-av`：`plan1157_state_carry.rs` 32 例、av-core 单元 9 例（`shell_host`）与 1 例（`json_value` 的序列化）；`ace-source`：`shell_ops.rs` 目录单元 5 例（其中 3 例是新的或改名）；`ace-facade`：`auto-lang-ace-host/tests/p1157_state_carry_bridge.rs` 16 例（`#![cfg(windows)]`）。`ace-host` 是共享同一批工具的宿主一致性组（`ace-conformance` 的套件），不含这些用例，作为回归对照一并运行。PLAN-1150 的 19 例车道用例与 14 例桥用例不变 | 同左 |

嵌入宿主用这对内建携带会话绑定时的四条约束（PLAN-084 的 T-03 据此实施；T-01 探针实测）：

1. 函数声明经前导源码还原，不走携带表；类型里有不可携带叶子的绑定不能保存——闭包字面量初始化的变量，或列表、元组里装着函数的变量——宿主生成的保存尾巴要把它排除在外。
2. 前导里的变量与用户新声明的同名 `fn` 冲突（`text/source.syntax`）：提交里出现 `fn X` 的声明时，宿主把绑定 `X` 从前导里去掉。
3. 同一作用域里重新声明变量是允许的，初始化式看得到先前的绑定（`var n = n + 1` 得 6）；其余绑定可以原样带回。
4. 裸表达式语句后面可以接保存尾巴；只有最后一条语句才可能是显示用的非 Unit 表达式，这一点与尾巴不冲突。

边界（接上一节的边界，另加）：

- **执行中取消的观察点**（仓外探针，只经两个公开 crate，对主线 `26acc694c`）：取消标志由调度器轮询。纯计算循环在置位那一拍结束（50 ms 置位，50 ms `Cancelled`）；带宿主回调的循环在下一次回调返回之后结束（300 ms 置位，300 ms，此前的输出保留）；标志预先置位时宿主一次都不被调用；回调在途时不被打破，2000 ms 的回调跑完才 `Cancelled`——打断在途的子进程是宿主自己的事；燃料预算只数指令不数墙钟，每次回调 2 ms 的循环跑了 177 s 才因 `InstrSteps` 被拒，时间上限只有 `wall`。
- **动态浮点没有算术**：`rows[0] + rows[1]` 对 `[1,2]` 得 3，对 `[1.5,2.5]` 是 `run/av.trap/DynTypeMismatch`，`rows[0] < rows[1]` 对浮点同样是陷阱。`shell_query` 交回的浮点字段与取回的动态列表一样；这是动态值车道既有的性质，不在本节扩展。类型化列表 `[1.5, 2.5]` 的加法正常。
- 类型化列表与名义记录保存后以 JSON 文本到达宿主，取回只能是 `state_load` 的动态值：整数元素可做动态算术，浮点元素不能，`.len()`、`.to_str()`、`print` 都不可用（上一节的 Dyn 限制）。恢复原类型需要宿主按源码还原。
- 类型化读取只建 `I32`、`Str`、`Bool`、`F32` 四种；`double` 可以保存（按 `F64`），取回经 `state_load_float` 窄成 `F32`。其他整数类型裸着或装在类型化容器里时在调用处被拒；装在 `Dyn` 元素的容器里时见「可携带的值域」。
- 列表字面量的元素要新值或 `.move`（`[s, s]` 得 `source.move-required`）；文本切片按 Unicode 标量计。
- 嵌套的列表字面量让前端线程栈溢出并中止进程（上一节已登记的前端递归性质）：公开桥缺省的 16 MiB 前端栈上 194 层起，2 MiB 上 22 层起、8 MiB 上 96 层起，32 MiB 上 255 层仍能保存。

## PLAN-1219：L0 `FFI Frame`、`stdlib/ace/avc/` 与 Linux 双端对齐（2026-12-04）

- **L0 `FFI Frame` 原语**：`stdlib/ace/asm/ffi_frame.at`（已接入 `std.ffi_frame`）提供纯 Auto `CView`、`CMutView`、`CResult`、`OpaqueHandle`、有界 C 路径校验 `ffi_check_cstr_path`（内嵌 NUL `-7`、超长 `-9`、零截断）与 `ffi_normalize_posix_errno` / `ffi_normalize_win32_error`，Windows AV 与 AC PE 零额外系统导入验证通过。
- **AV/C 骨架与双端验证**：`stdlib/ace/avc/` 落地 `fs`、`process`、`time` 三模块（`.at` 契约面 + `.c.at` Windows/POSIX 双端实现）；`ace-abi::rust_provider::{compose_avc_provider, open_delivered_avc_session}` 在 Windows 走 `cl /EP` + `cl /LD` 装载进 AV `ForeignStubTable`，Linux 端经 `scripts/verify_linux_1219.py` 交叉编译 `x86_64-unknown-linux-musl` 并在 `visus@192.168.29.131` 实跑通过。详细覆盖矩阵见 [av-c-provider-coverage](../stdlib/design/av-c-provider-coverage.md) 与 [av-rust-provider-coverage](../stdlib/design/av-rust-provider-coverage.md)。

## PLAN-1224：AC 原生 `OutBytes` 输出帧与 `ProcRunArgvW16` Win64 桩（2026-12-04）

- **原生 `OutBytes` 机器输出帧**：`ace-native` 的 `emit.rs` 在声明资源含 `ResKind::OutBytes` 时向 `foreign-status-runtime/1` 注册 `ace_foreign_fail`、`ace_foreign_out_acquire` 与 `ace_foreign_out_commit`；`lower.rs` 在 `emit_resource_foreign_call`（`Pure` 与 `Fallible` 双臂）经 `ace_foreign_out_acquire` 取 `(dst_ptr, cap)` 传给外库调用并在返回后经 `ace_foreign_out_commit` 提交实写长度，非零状态经 `foreign_failure_on` 具名陷阱。`out_frame_1064`（`v_frame_native_rust_and_c_providers_and_guards`）以 Rust provider（`f0_outread`）与 C provider（`f0_cout`）真 PE 链接运行通过（含 9 项守卫/跨代/越界负控，4/4 PASS）。
- **Win64 平台 ABI 桩与数值立即数/转换**：`platform_io.rs` 将 `PlatformOpKind::ProcRunArgvW16` 纳入 `is_sys973_kind` 并发射 `WINCALL` 桩；`closures_lower.rs` / `closures_layout.rs` 补全 `MirInstr::Conv`、64/8/32 位整数与浮点 `MirConst` 立即数（仅 `roots.is_some()` 平台路由开放，冻结非平台 `descriptors(m)` 不变）及 `BinOp::Num`，支撑 `ac_stdlib_1224` 5/5 PASS。

## Windows ACE 项目脚本的 console 与环境读取（PLAN-1330）

Windows 项目脚本宿主 `auto_lang_ace_host::project_script` 以普通 Auto 包编译消费入口与模块闭包。使用 `use env: get` 或 `use std.env.get` 按需装配仓内标准库。用户提供的同名本地模块优先于短名标准库别名。缺失环境变量返回空文本。

控制台捕获与读环境权限每次运行显式设置。只读环境后端拒绝 set/remove。入口及模块初始化器的可达调用与闭包目标通过 AV 链接；实际链接单元的每个宿主导入仍逐一核对授权。入口值、字节输出、取消、墙钟、资源拒绝及授权诊断各自保真。
