# ACE M2 Build — 工程增量多目标构建与预编译候选 SDK（PLAN-978）

状态：work 阶段交付稿（待独立 review 核验后定稿）。来源计划：
[978](../../plans/978-ace-m2-build.md)（r14 合同）。本文件是该包的规范落点
（SD-01/SD-PHASE/SD-HELLO/SD-NATIVE/SD-DETAIL/SD-ID-BOUNDARY/SD-PLATFORM-IO
共同目标；SD-LINUX-PHASE 见 §7）。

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
