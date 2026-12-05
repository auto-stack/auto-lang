# ACE M2 Build — 工程增量多目标构建与预编译候选 SDK（PLAN-978）

状态：work 阶段交付稿（待独立 review 核验后定稿）。来源计划：
[978](../../plans/978-ace-m2-build.md)（r14 合同）。本文件是该包的规范落点
（SD-01/SD-PHASE/SD-HELLO/SD-NATIVE/SD-DETAIL/SD-ID-BOUNDARY/SD-PLATFORM-IO
共同目标；SD-LINUX-PHASE 见 §7）。
- 清单文件名与 stdlib loader 的探测合同（PLAN-986 裁定，2026-12-06，按设计）：候选 SDK 的
  清单**有意**沿用 `install-manifest.json`。语言侧 loader（`crates/auto-lang-core/src/
  stdlib_assembly/loader.rs`，`repo_stdlib_root`）在未设任何显式 SDK 环境变量时，凭可执行文件
  目录下的 `sdk/` **或** `install-manifest.json` 认定"相邻受管安装"（只看存在性，不读内容与
  schema），随后固定读 `<exe 目录>/sdk/stdlib/auto`（`PORTABLE_ROOT = "stdlib/auto"`）；缺则具名报
  `selected SDK stdlib missing`，不回退开发检出或用户目录。因此：候选 SDK 应作为该 `sdk/`
  目录安装（而不是把可执行文件放进包根）；包内 stdlib 须声明在 `stdlib/auto/` 下——这是**约定，
  m2-build 不强制该前缀**，声明在别处的包会被 loader 判为缺 stdlib。布局对照：
  `sdk_identity.rs::p986_packed_stdlib_matches_the_loader_probe_layout`（单向：ACE 工作区不能
  依赖 auto-lang-core，loader 侧 `PORTABLE_ROOT` 变更不会使该例变红）。不带 stdlib 的候选包
  没有 `stdlib/` 目录，不得充当 `auto` 系可执行文件的已选 SDK。

## 1. 能力边界（已实现并验证）

`experimental/ace/crates/m2-build`（包 `ace-m2-build`）+ CLI `ac-build`：

- 一套工程构建身份/缓存/装配/恢复层，五目标：`av | native | a2r | a2c | a2py`。
- 源码构建 lane：AV 进程内执行（值观测）；native 进程内 cranelift+rust-lld 真
  PE 构建+进程运行；a2c/a2py 文件集 emit（真编译属显式 build-lane：
  rustc/clang/cl 为构建期工具，禁入日常测试体——2026-11-14 测试裁定）。
  **PLAN-1117 delta**：a2r 车道发射腿改走普通语言通道（session-less，
  `auto.a2x.rust.language.fileset/1`），a2c/a2py 不动。
- 预编译消费 lane（`ac-build run --sdk`）：先 selection 准入→runtime 兼容核对
  →再 dispatch；AV 进程内、native/a2r 只走 SDK 内**该目标自己**的预编译 exe（`targets/<target>/`，
  不以其他后端的 exe 代跑；PLAN-986）、a2py 经声明解释器
  执行生成的 `a2x_main.py` runner；缺预编译产物=具名拒绝
  `m2build.run.requires-build-lane`，不以 emit 冒 run。
- 候选 SDK：单根可重定位目录（`install-manifest.json` + `sources/` +
  `targets/` + `providers/` + 可选 `stdlib/auto/`），全部相对路径、逐工件
  sha256 校验、未声明文件/绝对路径/`..` 逃逸均具名拒绝。
- 受管安装事务（PLAN-986，`install.rs`；`M2Build::install_sdk`、`ac-build install` / `ac-build
  rollback`）：新包先写到根旁的 staging 兄弟目录并 `load_verify` 自检，再把旧根移到
  `.<name>.ace-prev`、staging 换入、对已安装根复验。任一步失败都让旧安装回到根位，新包
  不留驻；换下的旧版本保留为上一代，只由**显式** `rollback` 换回（运行错误不触发回退）。
  非空且不带 `ace-m2-build/sdk-recipe/1` 的根不认领（`m2build.install.unmanaged-root`）；
  根缺失而上一代在位（两次 rename 之间中断）时，下一次安装先把上一代放回。
  AV Rust-provider 包走其自身的闭包发布，不适用本事务（`m2build.install.rust-lane`）。
  永久验证：`crates/m2-build/tests/sdk_install.rs`（`ace.m2.p986.sdk-install`）。
- 包身份与宿主绑定（PLAN-986，`sdk_identity.rs`，`ace.m2.p986.sdk-identity`）：**同输入同工具
  封包字节一致**——AV 构建收据只记 schema/target/observed/channel，不记耗时；清单不携带任何
  本机绝对路径，native 的 linker 以二进制内容标识（`rust-lld@sha256:<hex>`），不是安装路径。
  含 AV 目标的包在清单 `host` 字段声明所打包的进程内执行器身份（`ace-av-core` +
  `av.core-i32/1 abc/<n>`，即打包进程链接的执行器）；`run_sdk` 与 `verify_sdk` 在任何派发前
  把它与本进程链接的执行器比对，不同即 `m2build.run.host-mismatch`（运行错误不回退、不换
  执行器）。`host` 为增量字段，旧包无该键照常装载。AV 包不含运行时，实际装载身份即宿主
  可执行文件内嵌的执行器，以该字段与清单对账。

## 2. 身份分层（ID-01..03）

| 层 | 身份 | owner |
|---|---|---|
| 语义键 | 既有 AXS*（不动） | a2x-store |
| 目标片段 | 既有 AXR*/AXC*/AXPY*（不动） | a2x-store |
| provider 构建 | 967 S967B `BuildIdentity`（原样消费） | ace-abi |
| 工程构建节点 | `ace-m2-build/project-build/1`（M978B 层，可再生缓存） | m2-build |

工程身份轴均为真实读：project/entry/caps/排序源(path,role,sha256)/stdlib 闭包/
grammar 轴（各 lane 自报）/工具轴（仅溯源，不作运行准入）/provider_build。
改 Auto body 只翻对应节点；未变 target 与 967 provider 缓存不受影响。

## 3. 运行兼容与选择（ID-02..04）

`RuntimeCompatibility`（`ace-m2-build/runtime-compat/1`）：consumer required 与
provider offer 在 OS/arch/env/位宽/端序/ABI域/接口schema/required 符号→签名哈希/
语义 owner/线程/运行依赖逐轴核对；**rustc 身份不参与**（不同 rustc 构建的兼容
provider 不误拒；同 rustc 标签不构成放行）。不兼容=dispatch 前具名拒绝
`m2build.compat.<axis>`。

`ProviderSelection`（`ace-m2-build/provider-selection/1`）：provider id/代次/
工件 sha 精确 pin/当前授权 grant。新工件哈希（required 子集完好）不自动升级
pin——须显式重 pin 后重新准入；授权逐次核验，恢复不继承历史授权。

## 4. 增量、CURRENT 与恢复

- 精确缓存：同身份命中=零生产零 spawn；身份漂移=按 lane 重产。
- CURRENT 发布：`replace_current_root` CAS；并发写败者具名 Boundary，无静默
  覆盖/丢更新。
- 失败保旧：坏收据行（外域 schema）具名拒绝 `m2build.store.poisoned-row`，
  旧有效身份继续命中；`restore` = 783 recover + M978B 可再生层 purge + CURRENT
  逐目标复验 live + 后续重建（恢复读回修复）。
- 进程 oracle：驱动 spawn seam 计数 + 归因进程快照（按父链归属本进程；
  cargo/rustc/bindgen/clang）。Auto body 编辑/重复运行的零工具进程断言用归因
  oracle，外部并发构建不误报。

## 5. 分发账目（ID-05..06，967→978→986）

recipe 即交接文档：每 target 一条 provenance 身份；构建工具只在
`build_inputs`（溯源，非运行需求）；运行闭包独立列（av-host/crt/解释器/
预编译程序）；provider 选择带 pin/授权映射。真实安装/升级/退役归 986/987。

## 6. 平台 I/O（Windows 腿）

native 产物 PE import 表由测试内 PE 头解析实测，所有导入 DLL 必须落在声明的
运行依赖族（kernel32/ucrt/vcruntime/api-ms-win-crt/msvcrt）。

## 7. Linux 移交（2026-11-15 裁定，r14）

本包 Linux 编译/运行/恢复验证腿全部 `deferred-required / NOT_RUN`，
owner=PLAN-1063；Windows 原 required 门不减；交叉编译成功或 Windows 仓外运行
不作为 Linux 支持证据。

## 8. 固定组

`ace-m2-build`（nextest `-p ace-m2-build --lib --tests`，
`scripts/test-groups.toml` 注册）；p978 永久用例分布于
`crates/m2-build/tests/{b0_closure,identity_cache,compat_selection,sdk_pack,restore_recovery,coverage_lanes,load_selection}.rs`。

## 附：PLAN-1107 追加（use.py 工程的 AV/A2PY 构建、缓存与分发）

> 本节追加到 `docs/specs/ace-migration/m2-build.md`，其他五目标的既有义务保持。

1. **车道选择**：项目源含 `use.py` 时，A2py 车道用 `cold_assemble_py`（Aggregates 单元 +
   中立 py 声明契约，自动补齐 `foreign.scalar`/`foreign.resource`，不留 retained env）；
   不含 `use.py` 的普通工程仍走冻结 Scalar cold 路径（无 py helper、无 ctypes provider）。
2. **构建计数（真实，非自报）**：冷构建 `rebuilt=true` 且 `fragments_produced>0`；
   同输入暖构建 `rebuilt=false`、`lane="cache-hit"`、零 `tool_spawns`；改 body 使
   `BuildIdentity` 变更并重产片段。
3. **身份轴**：`ProjectBuildIdentity` 覆盖 project 名、code caps、源/标准库内容、grammar
   identity、tool axes 与 participating provider artifact；provider 工件只在参与节点
   as-is 消费，不静默改写其他身份。
4. **运行与分发**：`build_sdk` 打包可重定位 SDK，`run_sdk` 用声明的 `python3 -B` 执行
   `a2x_main.py`；缺解释器 → `m2build.run.interpreter-failed`，缺声明包 →
   `m2build.run.runtime-dependency`（具名，不把 traceback 计为运行）；emit 从不执行程序。
5. **非 Python 回归**：既有五目标行为不变；A2py 的非 Python 工程不受 py 车道影响
   （`p1107_v08_…`）。证据：`crates/m2-build/tests/py_project_1107.rs`。

## 普通 AV Rust 工程与 SDK（PLAN-1113）

- **工程输入**：既有 `project.json` 和 `src/*.at` 包含普通 Auto 源入口。Rust 工程增加
  `rust_provider: {"source":"provider.rs","cargo_lock":"Cargo.lock"}`，两路径相对工程根。
  provider 的注解是绑定声明与 shim 的来源。带注解 Cargo 依赖需提供 `cargo_lock`，以
  `cargo build --offline --locked` 构建。工程 caps 显式声明外部调用授权。
- **身份与缓存**：967 provider 身份纳入锁文件 SHA-256。AV 工程节点另记录实际 DLL SHA-256；
  同一 provider 在 Auto body 变更后可复用。生成器、shim 和 rustc 身份用于构建与来源，
  SDK 运行兼容以当前 ABI、物理目标、符号签名与真实 DLL 运行依赖核验。
  完成端口的同步或异步模式进入符号合同摘要。提供异步端口时，SDK 声明 `multi` 线程
  模型并在执行前重核。
- **分发**：既有 `ac-build sdk --project <dir> --target av --root <dir> --out <dir>`
  打包 `targets/av/program.abc`、`targets/av/rust-program.json` 与
  `providers/rust/provider.dll`，由 978 recipe 声明摘要、授权与运行依赖。运行用
  `ac-build run --sdk <dir> --target av --grant <grant>`，先核闭包、pin、授权与运行
  兼容，再用当前 stub 表重验 ABC 并执行。此运行路径在源工程与编译工具不可见时已验证。
  重新打包先写入并验证新闭包，发布失败时保留旧可用 SDK。

## A2R 真编译腿与 SDK（PLAN-1116）

- **A2R build lane**：`lane_a2x` 对 A2r 目标在文本 emit 后走真实 rustc（scratch
  工作目录、spawn 计数 `rustc-a2r`），产出 `targets/a2r/<name>.exe`（PE）+
  `targets/a2r/build-receipt.json`（rustc 身份/entry）。source 腿只产文本 fileset
  与 assembly-manifest；编译是本显式腿，同 native 腿模式。`build_sdk` 的 A2r 臂记
  `msvc-crt` 运行依赖与 `rustc` 构建工具身份。
- **仓外消费**：`run_sdk` 对 A2r 将观察协议归一为值（`value:<n>`/`trap:` stdout），
  重定位 SDK 只需动态 CRT 族。工件 sha 失配具名拒；`restore` 读回旧可用根；业务
  edit 身份键变（构建命中分验）。证据：
  `crates/m2-build/tests/a2r_project_1116.rs`。
- **边界**：多模块（包）工程走 a2x-store 包冷路径（`ProjectInputs` 现单源限制）；
  m2-build 层 Rust 依赖 edit 缓存分验随包缝批。
