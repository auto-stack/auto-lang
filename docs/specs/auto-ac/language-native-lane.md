# 语言源原生车道（CST 语言前端 → 共享 Typed MIR → ace-native）

> Status: delivered（PLAN-1163 T-03，2026-11-30）。Owner: `experimental/ace/crates/native`
> (`ace-native`) 的 Language 臂。上游共用件：`ace-core` 的 CST 语言前端
> （`compile_language_source_with_metadata`）与 `ace-lowering` 的
> `lower_checked_auto_language`（共享 Typed MIR，`AUTO_LANGUAGE_MIR_LOWERING_VERSION`）。
> 范式的来源与总图见 [Design 64](../../design/64-cst-language-native-bridge.md)。

## 1. 车道定义

公共语言语料（`crates/auto-lang/test/cases/language.suite.ad`，`--target ac`）的**直接
AC 视图**就是本车道：同一份 Auto `.at` 源经受检前端、共享语言 lowering、`verify_mir`、
`split_units`，按指令族路由到三条既有发射后端，最后由 rust-lld 链接成真实 PE 并以进程
exit 判定。**零新前端、零新 IR**；AV/A2R/Gen1 车道读取同一份语料、行为不变。

- recipe：`ac/mir-native-language-v1`（worker 信封同 `mnworker/1`，诊断通道
  `source-v1` 严格模式）。
- 入口：`d_main`；i32/Bool 结果即进程 exit；script `fn main()`（Unit 结果）调用后 exit 0；
  script 尾值 `Dyn` 结果按 i32 载荷解箱后 exit（拒绝保持 70）。
- 诊断：前端 `Diagnostic{stage,code,message,span}` 原样成为
  `mn.unsupported.frontend`（`source_error.causes` 载荷），后端缺族以
  `mn.unsupported.backend/<code>`（`mn.unsupported.<kind>`）具名；**语言车道不回退标量面**
  （不同判据）。
- 发射后端的选择（模块级，指令族优先）：`Sched*` 且无 closure/容器指令 → 调度路由
  （[native-scheduler-and-unwind.md](native-scheduler-and-unwind.md) §1）；closure 指令 →
  closures 车道（PLAN-1170 起同车携带 List/Variant/Place 与记录方法单元）；List/Variant/Place
  指令或语言模块的 Dyn/Nil/Object 值面 → collections 车道；其余 → generic 车道
  （`LowerMode::Language`，numeric 值面 + console/1 host calls）。
- 放宽的 closures 域（容器/char/`DefKind::Method` 单元）只对语言路由生效，由驱动显式传标志；
  冻结的 closures tier/增量会话/冷生产者/恢复路径保持 1170 之前的白名单。

## 2. 值面

| 面 | 表示 |
|---|---|
| i8/u8/u32/f32/i32/bool/char | I32 立即数（char 即码点） |
| i64/u64/f64 | I64 位载体 |
| Str / StrView / Record / RecordView | 所有/借用文本对（ptr,len）与记录单元（详 [data-resource-contract.md](data-resource-contract.md)） |
| List / Variant / Place / Dyn / Object | collections 单元的 cell（详 [source-collections-variants.md](source-collections-variants.md)） |
| `Unit` | 零表示 token：只出现在 print 内建槽与 script `fn main()` 签名；无机器值 |
| console/1 `print`/`eprint` | generic 车道走既有 console/1 内联格式化 + `mn_console_write` shim；collections/closures 车道走 `ace-collections-runtime` 的 `mn_coll_console_{text,i32,bool,char}`（十进制/true-false/UTF-8/原文 + 单 LF） |
| F32/F64 的 console 文案 | AV 的 console 规则（NaN/Infinity/-Infinity；近整数且 <1e15 打印为整数；否则最短 round-trip）：`mn_coll_console_f64/_f32` 与 text-runtime 的 `ac_rt_own_display_f64/_f32`（no_std Dragon4） |
| `StrFind`/`StrTrim`/`StrUpper` | collections 车道 `mn_coll_str_find`/`_str_trim*`/`_str_upper`（`StrUpper` 为全 Unicode 简单大写，`ac_rt_own_upper`）；generic 车道走 text-runtime 的 `ac_rt_str_find`/`ac_rt_trim_range` |

## 3. 入口与退出

- i32/Bool 入口：`ac_start` 包装层调用 `d_main`，结果为 exit。
- Unit 入口（`fn main()` script）：包装层以无返回签名调用，exit 0。
- Dyn 入口（script 尾值）：包装层以 `mn_coll_dyn_take` + i32 描述符解箱 out cell，
  i32 载荷为 exit；解箱拒绝保持冻结 trap exit 70；解箱后两格 drop，live 审计为 0。
- 能力：语言单元携带 checked 模块的 `required_capabilities`（console/1、文本扫描等）；
  Nil-only 模块同样声明 `av.language-values/1`。

## 4. 族级覆盖（PLAN-1170 冻结实测，2026-11-30）

直接 AC 视图：**337 RUN / 286 SKIP**（PLAN-1163 为 264 / 359；PLAN-1170 翻转 73 行：
调度 21、闭包容器/方法单元/文本/字段/float 28、错误展开 24）。下表为语料目录的 RUN/SKIP；
每条保留行的当前实测码写在它自己的 `skip-reason`。其中 5 条（`ops.methods.1136.*`、
`av.parity.1084.null-check`/`null-display`）是 auto-script 语法源，属 N1 面域（PLAN-1164），
语言配方只收 `.at` 源。

| 族 | RUN | SKIP | 保留主码 |
|---|---|---|---|
| 01_controls / 02_basics / 04_text / 05_calls / 06_functions / 09_patterns | 68 | 10 | frontend、`mn.admit.*` 观测 |
| 03_numbers | 9 | 6 | frontend、runtime-value |
| 07_collections | 18 | 7 | frontend（多文件）、`mn.unsupported.*` |
| 08_types | 33 | 10 | frontend |
| 10_dynamic | 21 | 21 | frontend、`runtime-value`、`collections-observation` |
| 11_modules / 19_ffi | 0 | 28 | frontend（packages / F1，PLAN-1164、1171） |
| 12_ownership | 39 | 25 | `mn.admit.collections-closure`（Dyn 入口 10）、frontend、`mn.unsupported.mir` |
| 13_errors | 19 | 5 | frontend |
| 14_generators | 17 | 12 | frontend、`mn.invoke` 3、`D-1163-02` 3（该表为 PLAN-1170 时点；三条后经 PLAN-1371 关闭，五行已全闭） |
| 15_generics | 73 | 37 | frontend 24、多文件、owned 元素 place 5 |
| 16_comptime | 5 | 16 | frontend（CTE 未接入） |
| 17_async | 21 | 21 | future/deferred/detach（调度运行时无 future 单元） |
| 18_metadata | 5 | 13 | frontend、调度 future |
| 20_script | 1 | 69 | frontend（auto-script 入口域，PLAN-1164） |
| 21_composition / 23_stdlib | 7 | 6 | `mn.admit.mir`、`runtime-value`、frontend |
| 22_domain | 1 | 0 | — |

## 5. 具名边界（不承诺）

- AV 运行时语义（trace/取消/预算/错误消息字符串）不要求在原生面等价。
- 调度、错误展开、float 打印三条旧边界已由 [native-scheduler-and-unwind.md](native-scheduler-and-unwind.md)
  取代；该规范 §4 列出新的具名边界（future/detach、singleton、owned 元素 place、`Dyn(List)`
  动态下标等；`D-1163-02` 五行已由 PLAN-1364/1371/1372 逐行关闭）。
- CT（`#{…}`/`#if`）与包/多文件（`use`）：**自 PLAN-1171（2026-12-04，归档收据见 `docs/plans/archive/1171-ac-direct-frontend-parity.md`）起已接入直接 AC 语言车道**：
  - CTE：`ace-native/src/driver.rs::prepare_ct_language` 接入 `ace-source-cte`（`CtService::for_auto` + `prepare_auto_ct`），以 `ac.source.cte.scalar/v1` 能力门控制，缺能力/越权按 `source.cte.capability` / `cte.capability/denied` / `cte.resource/*` / `cte.type/value-domain` 精确拒绝。
  - 包/多文件：`ac_mn.rs` → `mn-worker.rs` → `driver.rs::compile_language_project` 复用 `compile_package_product_auto_prepared`，并按报错文件精确绑定 `source-v1` 的 `path`/`source_len`/`source_sha256`/`span`。
- 实测覆盖更新（PLAN-1171，2026-12-04）：`case-ac-language-parity` 活跃 `ac-direct` 由 408 增至 **508 PASS / 135 SKIP / 0 FAIL / 0 ERROR**（`67` `AC-SCOPE-PYTHON`、`67` 移交 `PLAN-1223` 含模块全局/lowering/place/variant-arm、`1` 移交 `PLAN-1226` `cookbook.asynchronous.002_timeout`）。
- 实测覆盖更新（PLAN-1223，2026-12-04，代码合入 `9bc3f5d4bc`）：`case-ac-language-parity` 活跃 `ac-direct` 由 508 增至 **528 PASS / 115 SKIP / 0 FAIL / 0 ERROR**（+20 行：`12_ownership/borrows-moves` 6、`14_generators/yield-close` 7、`15_generics/list-methods` 4、`15_generics/spec-dispatch` 1、`17_async/tasks-actors` 1、`20_script/python-mixed` 1）；`ace-native`（`--lib --test conformance --test sched_m2_1067`）**324/324 PASS**、`case-ac-native` **PASS**（44 checks）。同时 `collections_artifacts::put_blob_from_file` 在保留 8 MiB `Partition::Io` 冻结上限的前提下改为按 `PAGE_BYTES`（256 KiB）流式持久化 `ace_collections_runtime.lib`，关闭 `D-1180-01`（`ACE_NATIVE_RUNTIME_MODE=run-debug` `collections_paged_coff_hit_keeps_required_closure_and_bounds_page_reads` **PASS**）。`Arm::Language` 的 `verify_mir` 失败现经 `MnError::MirVerify` 映射为 `source-v1` `stage: "verify"`（`mir.*`）。余 115 SKIP 中 67 属 `AC-SCOPE-PYTHON`（`PLAN-1164`）、48 属既有前端/运行时显式边界（`PLAN-1068` 其余前置与后续裁定）。

## 6. 同源比较入口与桌面 AC 边界（PLAN-1378 B10，2026-12-19）

- **可比较入口。** 当前直接 AC 在同一 x86-64 Aunix 上的可比较入口是
  `scripts/ace_linux_suite.py --stage hello` 与 `--stage language`（`ace-linux-bundle/3`）：
  hello 的 AV/AC/A2R 以同一 `hello.at`、同一修订和同一 manifest 判；语言同源样本至少含
  `av.parity.1078.baseline-value`（14）和 `av.parity.1085.multifile-call`（42，带 `lib.at`），
  三分端逐行判定。它执行静态 x86-64 musl 控制台 ELF，使用
  `ac/mir-native-language-v1`；A2C 或测试框架结果单列，不充直接 AC。不得把该入口的存在外推为
  GUI/桌面 AC 支持。
- **桌面选路边界。** M3 的安装态入口 `ui-desktop --launch-installed <app_id> --render-mode
  independent|rq` 只接受 `package-manifest.json` 的 `engine == "a2r"`，不提供 AC 选择；
  `--ace-launch --ace-engine ac` 属于候选 ACE 宿主入口，会设 `AUTO_UI_ENGINE=ac` 并拉起
  `auto-ui-tool --internal-vm-exec-ace`，但要求候选身份清单和 `auto-ui-tool.exe`，不是 B05
  安装态路径。两者不可混写。
- **选择后的首个技术阻断。** AutoUI 的 Linux 构建在
  `auto-ui-runtime/src/ui/mod.rs` 以 `cfg(all(windows, feature = "ace-bridge"))` 排除
  `ace_ac_guest`，`BridgeEngine::Ac` 也仅 `cfg(windows)`；即使运行环境给出
  `AUTO_UI_ENGINE=ac`，`NodeDesktopBridge::load`/`load_app_in` 先经
  `require_guest_platform()` 返回 `ace.desktop: ac guest requires Windows`
  （`ace_node_desktop.rs:3563-3571,3583,4540,4859`）。模块侧更远：`acmod_load::LoadedModule`
  仅 `cfg(windows)`，用 `LoadLibraryExW`/`GetProcAddress`/`FreeLibrary` 和
  KERNEL32/BCRYPT PE 导入表（`crates/native/src/acmod_load.rs`），`ace_ac_guest.rs` 绑定
  `<stem>.acmod.dll`。Linux 没有 ELF64 `.so` AC 装载器、host ABI 表或挂载/dispatch 路径。
- **未达层与复验。** 选择后的 Linux 模块生成、装载/实例状态根、host ABI、Counter 业务派发、
  可见状态、首帧/事件到可见延迟，以及关闭、失联、重开和旧实例回收均未验；不能签发桌面 AC
  能力。补上 Linux AC 宿主/装载器并由 B07/C02 责任仓给同版公开入口、包、宿主和真实图形会话后，
  才对原 `002-counter`（0→ArrowUp 1→点击加号 2→重开 0）及（若有）只改 Inc 的变体（2/3），
  在独立窗与 RQ 两列分别复验。宿主/图形会话缺位是尚未验收的环境前置，不是已证明的 AC 阻断；
  控制台 `hello` 记录或 A2R 产物不能改标为桌面 AC 耗时。

## 7. 目标、恢复与错件校验的可观测结果（PLAN-1385，2026-12-19）

直接 AC 的 Linux 语言车道（`linux_lang.rs` 的 `build_direct_ac_linux*`）仍只交付 `x86_64-unknown-linux-gnu`。目标受检入口 `build_direct_ac_linux_for_target` 与 `build_direct_ac_linux_project_for_target` 先结算目标，再进入同一前端、降层、发射与链接；`TargetDesc::LINUX_X86_64` 与旧入口的结果逐项相同。对 `aarch64-unknown-linux-gnu` 的请求返回 `LinuxAcBuildOutcome::Error { code: "mn.unsupported.target" }`：不编译、不暂存、不写 `out_elf`，已有的上一份产物字节不变。把已交付的 Windows 目标 `x86_64-pc-windows-msvc` 递给这两个 Linux 门同样返回 `mn.unsupported.target`（它有自己的 PE 车道），即使所附运行库对 Linux x86-64 完全合法。被递给 x86-64 运行库的 AArch64 请求先被目标拒绝；x86-64 请求配另一种机器的运行库返回 `mn.unsupported.target-runtime`。目标描述、能力分级与守卫位置的规范源是 [Linux 原生平台 §5](linux-native-platform.md)。

以下结果由 `ace-native` 库内 `mn_target::plan1385_tests`（`plan1385_` 前缀，日常 16 例）钉住，均走真实入口：

| 观测 | 入口 | 结果 |
|---|---|---|
| 同源 x86 A → AArch64 B → x86 A | `emit_console_unit_elf`、`put_unit_elf`/`get_unit_elf`、真实 `ManagedStore`（关闭再重开） | A 的冷键与恢复键逐分量相等；B 的键只在 `abi`、`target`、`runtime` 三轴上不同，前端事实（owner、unit、symbol、fp、flags、backend、mir 两轴）相同；B 的生产与恢复均 `mn.admit.target`，B 的槽位始终为空；A 每次恢复的字节相同；同一单元的 Windows meta 在 A09E 层是干净未命中 |
| 信封换轴 | 手写的 `mn-elf 1` 信封：`target`、`abi`、`runtime` 单轴或全换 | `mn.admit.<首个不等的轴>`；准入按文件顺序先比 `abi` 再比 `target` |
| 外层摘要自洽、内部错件 | 摘要与长度按篡改后的内容重算 | 只有内部准入能识别：`e_machine` 183 → `mn.admit.elf`；内含 COFF → `mn.admit.elf` |
| 陈旧摘要 | 信封保留原件摘要，正文翻转一位 | `mn.admit.sha256` |
| 说谎的请求 | x86-64 triple 配 Windows 的 ABI 与运行时标签，槽内信封完全自洽 | 读取存储之前 `mn.admit.target` |
| 声明不能覆盖实际文件 | `linux_lang::publish_and_audit`、`platform_io_linux::audit_elf_dependencies`、A10 `get_link_manifest_for` | `e_machine` 183 的副本被拒，上一份产物保留；声明 Linux triple 的清单在 Windows 准入处 `mn.admit.manifest` |

每个负控都有同构的正控：手写的未篡改信封可以恢复，并且所有拒绝结束后原件仍可恢复。

显式重放不计入日常并集（`--run-ignored only`）：`plan1385_v01_legacy_store_artifact_is_consumed_explicit` 恢复基线修订写入的存储（需 `PLAN1385_LEGACY_STORE` 与 `PLAN1385_LEGACY_RECORD`）；`plan1385_v04_real_linked_elf_audit_and_publish_explicit` 以 rust-lld（Windows）或 `ACE_LINUX_ELF_LINKER`（Linux）真实交叉链接一份 x86-64 静态 ELF 后驱动发布门。
