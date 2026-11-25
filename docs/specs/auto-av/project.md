# auto-av

> PLAN-896当前组织：上述ACE相关实现统一属于`experimental/ace/Cargo.toml`独立workspace（单Cargo.lock/同树target），各子目录为成员包，不再是独立workspace。库ace-av-core与驱动/worker包ace-av位于crates/av-core、crates/av；AV仍为实验实现，不替代现行语言默认VM。普通语言cargo t不构建ACE；cargo t ace选择常规集合，模块常规组排除`::performance::`，显式ace-perf保原专项和适用条件。

> **Status**: experimental

PLAN-798。实际Rust包：`experimental/ace/crates/av-core` 的ace-av-core与 `crates/av` 的ace-av，统一ACE workspace/锁；不替代产品旧AutoVM，不改变默认CLI/UI/CTE。

Checked HIR → Typed MIR → ABC decode/verify → 私有LoadedModule → Rust AV。解释器使用显式frame/slot栈和受限dispatch，支持i32/bool、控制流/直接调用和精确trap。

- [ABC与执行](abc-core-i32.md)
- [数据布局与纯值 record（av.data/1，PLAN-820）](data-layout.md)
- [owned Place 与清理（av.owned/1，PLAN-821）](place-ownership.md)
- [缓存、资源与验收](cache-and-conformance.md)
- [类型化集合与 Variant（av.collections/1，PLAN-822）](collections-variants.md)
- [类型化闭包环境（av.closures/1，PLAN-823）](closure-environments.md)
- [入口/Unit 执行（av.entry-unit/1，PLAN-862）](entry-and-unit-profile.md)
- [MIR](../auto-mir/core-i32.md) | [数据 MIR](../auto-mir/data-place-profile.md)

AV 侧在线函数替换已由 PLAN-866 交付（常驻运行+调用边界安全点+换解析恢复，见 [resident-online-reload](resident-online-reload.md)）；完整AJ/发布器与 native 在线装载（I08 native 列，owner=native loader 能力包）仍不在。实际增量边界以缓存合同为准。

PLAN-820 交付独立 data profile `av.data/1`（AVAD wire v1/profile 2，语义
版本 1/1/1 独立轴；core-i32 的 1/2/1 与 AVAB 字节语义不变）：宽标量数据+
纯值 record+字段 Place，合同见 [data-layout](data-layout.md)与
[data-place-profile](../auto-mir/data-place-profile.md)。非目标：宽标量算术/
str/借用/Drop/List/enum/闭包/Dyn/NaN-boxing、生产默认接线、native 新数据
lowering。825 执行优化、826 紧凑 wire 不冒领未交付能力；821–824 后继边界
以各自实际交付为准。


PLAN-827 通过既有 ac-av 消费者建立有界实验性标量源码文件验收基线。
AP-01/AP-22 执行、AP-23 精确 trap；G0 库存与语义差异保持显式。不切换默认
CLI/UI/CTE，不新增通用脚本/stdlib/host IO，不退役旧 VM。源码支持与未来
能力缺口记录于 [language-support](language-support.md) 与
[source-program-conformance](source-program-conformance.md)。


## PLAN-821：av.owned/1 owned Place profile

PLAN-821 交付独立 owned profile `av.owned/1`（profile id 3，AVAD wire v2，
语义版本 1/1/1）：char/borrowed str/owned Str 与拥有 Str 字段 record 的
Place 拥有型读写、借入 record（RecordView）、mut record 写回全部参数形状
（单 mut/混只读/双 mut/owned Str 返回）与全部 owned 指令（含 FIELDMOVE
逐字段语义）。合同见 [place-ownership](place-ownership.md) 与
[owned-access-profile](../auto-mir/owned-access-profile.md)。**当前无运行期
失效句柄校验、旧帧/跨 store 拒绝或 generation 回绕退役保证**（r6 用户裁定
的静态类型/借用检查边界）。非目标：部分字段 move（源值层面）/完整 NLL/
用户析构/循环共享/GC/List/闭包/Dyn/async/native ABI。


## PLAN-822：av.collections/1 类型化集合 profile

PLAN-822 交付第四 profile `av.collections/1`（AVAD v3/profile id 4，语义
版本 1/1/1）：受控 List、Option/Result/有限名义 Variant 与 Index Place 的
typed 元素存取/转移/清理。合同见
[collections-variants](collections-variants.md) 与
[collection-place-profile](../auto-mir/collection-place-profile.md)。
**非目标**：source 支持面（fixture-only）、Map/Set/迭代器/借用元素容器/
循环共享、record 容器字段、List 嵌 List、native/CTE 扩面。后继增量消费与
授权面见 [resident-function-install](resident-function-install.md)。

## PLAN-823：av.closures/1 闭包环境 profile

PLAN-823 交付 `av.closures/1`（profile id 6、AVAD wire v5、TY_CLOSURE tag 17、
语义版本 1/1/1）：typed owned 闭包环境、move/显式 clone 逃逸捕获、静态可证
非逃逸同步借用、受检间接调用与 env/frame 身份；A23 代码层与新进程恢复。
合同见 [closure-environments](closure-environments.md) 与
[closure-capture-profile](../auto-mir/closure-capture-profile.md)。
**非目标**：源码闭包语法/前端推导、共享 RC/Copy 闭包、async/生成器、跨线程、
native ABI/JIT、持久闭包。与 824 的身份划分（v5/6/17/0x32-0x34 vs
v4/5/16/0x2F-0x31）与交叉拒绝为现行合同，整合前旧登记为历史。

## PLAN-824：av.dynamic/1 动态值 profile

实验 profile `av.dynamic/1`（profile 5、AVAD v4）：受检显式擦除、类型查询/恢复与独立 portable owned 树冻结。实际类型、预算、取消和恢复边界见 [dynamic-portable-values](dynamic-portable-values.md) 与 [MIR profile](../auto-mir/dynamic-cast-profile.md)。不交付通用源码 Dyn、复合 CTE、native/FFI 或闭包冻结。

## PLAN-825：标量 LoadedProgram 优化执行层

`av.core-i32/1` 的私有装载执行层与受检参考路径共存：O(1) 逻辑 PC 查表、驻留参数表、按函数身份复用索引与共享执行预算。实际边界、可观测与 recipe 规则见 [loaded-program-runtime](loaded-program-runtime.md)；对标口径见 [runtime-benchmark-method](runtime-benchmark-method.md)。不扩 source/类型/CTE/native 面，不引入 JIT/unsafe/NaN-boxing；data/owned/collections 等已交付 profile 保持具名受检参考路径，未获标量优化 fallback。

## PLAN-826：紧凑 ABC wire 世代（AVAC/1）

- 实际优化面：同一标量语义 profile 的第二 wire 世代，raw 体积全组更小（13 组实测 ratio 0.361–0.856；852 五源基线 917/1739=0.527；gzip 同算法同参数分列见 bench 口径）。密度目标 BIN=5B/COPY=3B/RETURN=2B/CONST=3B（section 差分实测）。
- 未实现面如实登记：短立即数/slot 复用/指令融合/常量池重写未实现（未来采用需新 wire version 与独立语义/密度反控）；不承诺公共稳定 ABI；无 lazy trust/JIT。
- data/owned/collections/closures/dynamic 仍为 legacy 受检参考路径（compat 回归 5+7+8 无扩面/退化）。

## PLAN-862：av.entry-unit/1 入口/Unit 执行 profile

- [entry-and-unit-profile.md](entry-and-unit-profile.md)：AV 的第七个独立执行 profile（profile id 7）——结果通道新增 **Unit 真值**（`Value::Unit`，零宽度，永不等于 `I32(0)`），wire 头部携带 `EntryKind::{Int,Unit}` 并双向校验（`mir.entry-kind`），Unit slot 只作 unit 入口的 return 操作数（`mir.unit-placement`）。
- 身份三元组独立：MIR `auto.mir.av-entry-unit/1`、ABC `auto.abc.av-entry-unit/1`（新 magic `AVAU` v1、profile id 7）、producer `plan862/av-entry-unit`；AVAB/AVAD v1–v5 与之互不可读，旧 owner schema 被 `mir.schema-profile` 拒绝。
- 恢复/缓存按 profile 独立命名空间；新进程 decode+verify 复现入口 kind 判定；命中路径 AV 仍执行；body-edit 只重建被改 unit；执行预算不提高、不新增分配通道。
- 验收：probe `av_entry_862` 13 例 + 语料 U01–U10（`scripts/verify-av-862.ps1`），含 Unit≠0 正反两面与判别力反控。


PLAN-868 起 probe 不再是 HIR→MIR lowering 的提供者：唯一实现出库至共享 crate
`experimental/ace/crates/lowering`（字节级纯搬移，等价性以 11 族 151 check 双腿逐项比对
证实），probe 仅为消费者之一（另两处：ac-mir-native、ac-cte-probe）。lowering 契约
版本经 `mir-lowering` 报告轴上报（详见
[auto-mir/hir-lowering-boundary](../auto-mir/hir-lowering-boundary.md)）；av-worker/
会话/cache 宿主职责与 av 各 profile 合同不变。

### PLAN-863: typed host-console profile

`av.host-console/1` / AVHC/1 / profile 8 executes typed print/eprint from real Auto source with separate host imports, current-grant admission, bounded output and portable artifact reauthorization. Exact lifecycle/budget/diagnostic contract is in `host-import-and-console.md`, source syntax/formatting in `../auto-ac/source-console-output.md`. Whole-module console only; old profiles keep their contracts. This does not switch default CLI/SDK engines, expose arbitrary host FFI, or add FS/network/stdin/async/native/resident-console support. C-29 has this AV output surface; peer parity remains explicitly unverified.

来源：[PLAN-863](../../plans/archive/863-av-console-host-import-and-print.md)。

## PLAN-913：闭包来源绑定恢复（R3 关闭）

闭包域新进程恢复有独立入口：caller 持有 parent 观察到的来源 root（manifest id +
强摘要），新进程按 id **有界**读取 manifest、声明上下文与每单元 ABC，逐层
envelope→decode→`verify_abc_bytes` 深验后 admit 并 `restore_install`（与
`apply_revision` 同一安装事务，P 轴为 0、R 轴如实非零），随后可继续一次普通单
lambda body 暖编辑。来源 root 是 `A23-R` 私有层、root kind
`source-recovery-current`，以 `RequiredData` 闭包单元与声明上下文，发布原子 +
`accepted_generation` CAS，任一间隙失败不交 ticket。store 的 root/index 只是
提示，授权来自 caller 持有的 id+摘要。合同见
[closures-source-recovery](closures-source-recovery.md)；测试面见
[ACE M1 语料](../auto-test-case/ace-m1-conformance.md) 的 `PLAN-913` 节。
**非目标**：通用 source 缓存平台/全局层号重排/远端签名信任/Native 或 A2R 恢复/
活 env 持久化。

## PLAN-1026：Python 互操作（av.python/1，AV 切片）

普通 Auto 源码以 `use.py <module>: <members>` 导入 Python 成员，经统一 Schema/CST →
共享受检 HIR → 唯一 HIR→MIR lowering → AV foreign stub → 967 生成的 C 兼容 shim →
**可选** Rust 适配器（pinned PyO3 → CPython）执行真实 Python 调用；应用作者不写
`py_*` 桥，也没有手工 manifest/预处理步骤。公开产品入口是
`ace_abi::py_session::PySession`；固定组 `cargo t ace-python`（10 例，含 §5.1 CPU
PyTorch 训练闭环与独立原生 Python 参考对拍）。运行合同、17 op 帧操作、封送/错误类、
生命周期与准入见 [python-interop](python-interop.md)；架构决策与 ABC 族门见
[architecture](architecture.md)；python 通道的 console 面见
[host-import-and-console](host-import-and-console.md)。

**边界**：AV-only 切片（CPU、串行、单解释器、Windows x64 冻结环境、GIL 标准
CPython）；普通无 `use.py` 程序不构建/不加载 CPython；新 A2PY 与其他后端的 Python
运行适配未交付（具名拒绝，不静默回落旧引擎）；不实现 GPU/CUDA、跨线程/回调 Python、
模型序列化、全部 Python 协议。本切片**不**代 967 四端签章，也不改 M2 退役分母。

## PLAN-1132：文本标量读取与范围投影的扫描状态

`char_at`、`len_bytes` 与 `slice` 读文本时不再复制缓冲、也不再每次解码整段文本。每个文本存储自带一份**可复用遍历状态**（`owned_text::TextScan`）：拥有字符串的 `StrBuf` 和常量字面量的 `StaticText` 各一份，视图经 `Rc` 共享同一存储，所以子视图延续同一份状态。

- **成本**：一次读只走与上一次访问之间的距离。顺序读每个标量是常数步；回退时取「从当前位置倒退」与「从头走」中较短的一条。全程按索引读 n 个标量、或读相邻的两标量窗口，总步进与文本字节数成正比（debug 构建、Windows：131,071 标量约 2–3 秒；改前 32,768 标量即需 21–26 秒）。拥有字符串转视图（`View`、`Borrow`、字段与列表元素取视图）和字面量物化读缓存的标量数，不再每次重数。
- **适用输入**：拥有 `Str`、其任意子视图、模块常量字面量。主机侧单次调用的入口（`json_value.rs`、foreign 视图、签名投影、`config_document` / `platform_io` 的 `view_bytes`）仍用无状态的 `scalar_range_to_bytes`，每次调用做一次 O(字节数) 投影。
- **资源归属**：状态定长（约 24 字节）、不分配，随存储的 `Rc` 载荷一起分配与释放；它不是 arena 缓冲，不计入步数或槽位预算，释放账本与改前相同。首次访问做一次 UTF-8 校验和一次标量计数，量级与改前每次调用的成本相同。
- **有效期**：状态只在存储字节不变时有效；两种存储造出后都没有写字节的入口。输入替换产生新缓冲，自带新状态；旧视图按快照规则继续读旧缓冲和它的状态。视图作废、失败、分配故障与取消的路径未改：单次读最坏仍是一次 O(字节数) 定位，没有新增轮询点。
- **合同不变**：Unicode 标量索引、半开区间、`StrIndex` 陷阱与回退规则照旧。存储不是合法 UTF-8 时状态拒绝服务，调用方回落到 `char_at` / `scalar_range_to_bytes` 取得原有诊断；存储区间反向时 `len_bytes` 同样回落。

- **观测**：线程局部的 `scan_bytes_walked()` 累计游标走过的字节数，`reset_scan_walked()` 清零；它只报告，执行不读它。规模用例在 `::performance::`（`cargo t ace-perf`），以步进数对字节数的上界为主判据。

来源：[PLAN-1132](../../plans/archive/1132-av-unicode-text-scan-performance.md)。

## PLAN-1139：视图上的 `char_at` 以视图自身为界

`char_at` 的索引域是**它自己的视图**，与 `slice` 的 `[start, end)` 校验同一域，也与 native / mn 两条腿既有的行为一致（`ac_rt_char_at(ptr, view_len, idx)` 与 `mn_coll_str_char_at` 都在视图自己的字节范围上解码）。`0 <= i < view.len()` 成立后才把索引定位到原存储；越界即 `StrIndex` 陷阱，不读视图末尾之后的存储。

- **实测范围**：`"A中😀e".slice(1, 3)`（存储标量 1/2 = `中`/`😀`）的索引 0/1 读 `中`/`😀`，索引 -1 与 2 都陷阱；`slice(2, 2)` 的空视图任何索引都陷阱；嵌套视图按自己的范围计。原字符串自己的域不变：`text.char_at(3)` 仍是 `e`。
- **与旧行为的差异**：PLAN-1132 之前（并保留到 1132 交付）视图索引按**存储**判界，`"A中😀e".slice(1, 3).char_at(2)` 会读到存储标量 3 的 `e`。该结果与 native/mn 两条腿不一致，见 `KNOWN-DEBT-AND-RISKS.md` 的 D-1132-CHARAT-VIEW-BOUND；本计划关闭该条。
- **扫描成本不受影响**：边界检查只看视图的标量跨度，`TextScan` 的定位/回退规则与步数计费未改；子视图按索引顺序读仍与字节数成正比（前向与反向两遍读 8,188 标量子视图均在预算内）。
- **验证**：指令级（手写 MIR 的 `StrCharAt` 打在 `StrSlice` 子视图上）与普通源码入口各一组，`experimental/ace/crates/av/tests/cases/plan1139_char_at_view_bounds.rs`；原 1132 固定用例同步改为新合同（`plan1132_v01_out_of_domain_access_keeps_the_str_index_result`）。
